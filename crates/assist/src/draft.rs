//! The copy of the open document the assistant edits, and the tool table over it.

use std::collections::BTreeSet;

use craft_assist::Change;
use craft_mcp_server::{Effect, text_result, tool};
use pdfcraft_automation::tool_access::ToolAllowlist;
use pdfcraft_automation::{Automation, Content, tools};
use pdfcraft_engine::DocId;
use serde_json::{Value, json};

use crate::tools::OFFERED;

const INSTRUCTIONS: &str = "You are editing one PDF through the tools listed. Pages and positions are 1-based; rectangles are in PDF points \
with the origin at the top-left of the displayed page. Read before you change: use text_paragraphs or text_lines to find the number of what you \
edit, and text_replace for the same wording on many pages. Text in a scanned page may be an invisible layer over a picture: say so instead of \
guessing. Every edit can be undone by the person, who sees a summary and accepts or rejects it. Do not claim a change you did not make.";

/// The assistant's copy of the open document: a headless session with that one document, whose
/// tools are the vetted set in [`OFFERED`].
pub struct PdfDraft {
    automation: Automation,
    doc: DocId,
    /// The open document's edit generation when the copy was made: [`crate::PdfWorkspace`]
    /// refuses to apply the result to a document that moved on.
    pub(crate) base_generation: u64,
    base_edits: u64,
    changes: Vec<Change>,
    listed: Vec<Value>,
}

impl PdfDraft {
    /// A copy of the document `bytes` (a whole PDF as Save would write it), named `name`.
    pub(crate) fn new(name: &str, bytes: std::sync::Arc<Vec<u8>>, base_generation: u64) -> Result<Self, String> {
        let allowed = ToolAllowlist::parse(&OFFERED.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(","))?;
        let mut automation = Automation::new().with_allowed_tools(Some(std::sync::Arc::new(allowed)));
        let doc = automation.open_bytes(name, bytes).map_err(|e| e.to_string())?;
        let base_edits = generation_of(&automation, doc);
        let listed = list_tools();
        Ok(Self { automation, doc, base_generation, base_edits, changes: Vec::new(), listed })
    }

    /// The copy as a whole PDF, with every edit the assistant made.
    pub(crate) fn bytes(&self) -> Result<std::sync::Arc<Vec<u8>>, String> {
        self.automation.session().save_bytes(self.doc).map_err(|e| e.to_string())
    }

    /// Whether the assistant changed the copy.
    pub fn is_edited(&self) -> bool {
        generation_of(&self.automation, self.doc) != self.base_edits
    }

    /// What the assistant changed, one line for each tool call that changed the copy.
    pub(crate) fn changes(&self) -> Vec<Change> {
        if self.changes.is_empty() && self.is_edited() {
            return vec![Change { summary: "The document was changed".into(), location: None }];
        }
        self.changes.clone()
    }
}

fn generation_of(automation: &Automation, doc: DocId) -> u64 {
    automation.session().get(doc).map_or(0, |d| d.edit_generation())
}

/// The offered tools as MCP definitions. The document is not an argument: the copy holds exactly
/// one, which every call is made on, so the model cannot address anything else.
fn list_tools() -> Vec<Value> {
    let wanted: BTreeSet<&str> = OFFERED.iter().map(|(n, _)| *n).collect();
    let mut out = Vec::new();
    for def in tools() {
        let Some((_, effect)) = OFFERED.iter().find(|(n, _)| *n == def.name) else { continue };
        debug_assert!(wanted.contains(def.name));
        let mut schema = def.input_schema.clone();
        if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            props.remove("doc");
        }
        if let Some(required) = schema.get_mut("required").and_then(Value::as_array_mut) {
            required.retain(|r| r.as_str() != Some("doc"));
        }
        if schema.get("required").and_then(Value::as_array).is_some_and(Vec::is_empty)
            && let Some(o) = schema.as_object_mut()
        {
            o.remove("required");
        }
        shorten(&mut schema);
        out.push(tool(def.name, def.title, &first_sentence(def.description), schema, *effect));
    }
    out
}

/// The tool table is sent with every request, and the automation descriptions are written for
/// people reading docs: keep the first sentence of each, so a small model's context is not spent
/// on prose (the full table was about 70 KB, 12,000 tokens).
fn first_sentence(text: &str) -> String {
    let text = text.trim();
    let end = text.find(". ").map_or(text.len(), |i| i + 1);
    let cut: String = text[..end].chars().take(160).collect();
    cut
}

fn shorten(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            if let Some(Value::String(d)) = map.get_mut("description") {
                *d = first_sentence(d);
            }
            map.remove("title");
            map.remove("examples");
            for v in map.values_mut() {
                shorten(v);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(shorten),
        _ => {}
    }
}

impl craft_mcp_server::Tools for PdfDraft {
    fn instructions(&self) -> String {
        INSTRUCTIONS.to_string()
    }

    fn list(&mut self) -> Vec<Value> {
        self.listed.clone()
    }

    fn call(&mut self, name: &str, args: &Value) -> Value {
        let Some((_, effect)) = OFFERED.iter().find(|(n, _)| *n == name) else {
            return text_result(format!("`{name}` is not available here"), true);
        };
        let mut args = match args {
            Value::Object(map) => map.clone(),
            Value::Null => Default::default(),
            _ => return text_result("the arguments must be an object", true),
        };
        args.insert("doc".into(), json!(self.doc.0));
        let args = Value::Object(args);
        let before = generation_of(&self.automation, self.doc);
        let result = self.automation.call(name, &args);
        let changed = generation_of(&self.automation, self.doc) != before;
        match result {
            Ok(content) => {
                if changed && *effect != Effect::ReadOnly {
                    self.changes.push(describe(name, &args));
                }
                content_result(content)
            }
            Err(e) => text_result(e.to_string(), true),
        }
    }
}

/// A tool's result as an MCP result: JSON as text, pictures named but not carried (the assistant
/// is offered no tool that returns one).
fn content_result(content: Vec<Content>) -> Value {
    let blocks: Vec<Value> = content
        .into_iter()
        .map(|c| match c {
            Content::Json(v) => json!({"type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}),
            Content::Png { .. } => json!({"type": "image", "mimeType": "image/png", "data": ""}),
        })
        .collect();
    json!({"content": blocks})
}

/// One line for the proposal bar: what the call did and where.
fn describe(name: &str, args: &Value) -> Change {
    let title = tools().into_iter().find(|t| t.name == name).map_or(name, |t| t.title);
    let pages: Vec<u64> = match (args.get("pages").and_then(Value::as_array), args.get("page").and_then(Value::as_u64)) {
        (Some(list), _) => list.iter().filter_map(Value::as_u64).collect(),
        (None, Some(p)) => vec![p],
        _ => Vec::new(),
    };
    let summary = match pages.as_slice() {
        [] => title.to_string(),
        [one] => format!("{title}, page {one}"),
        many => {
            let shown: Vec<String> = many.iter().take(6).map(u64::to_string).collect();
            format!("{title}, pages {}{}", shown.join(", "), if many.len() > 6 { "…" } else { "" })
        }
    };
    // A link's address is what the person must see before accepting: text in the document can
    // push the model into adding someone else's link.
    let summary = match (name, args.get("url").and_then(Value::as_str)) {
        ("link_add" | "link_edit", Some(url)) => {
            let shown: String = url.chars().take(200).collect();
            format!("{summary} to {shown}{}", if url.chars().count() > 200 { "…" } else { "" })
        }
        _ => summary,
    };
    Change { summary, location: pages.first().map(|p| format!("p:{p}")) }
}

craft_assist::mcp_tools!(PdfDraft, craft_mcp_server);
