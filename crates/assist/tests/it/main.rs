//! The assistant's adapter over a real document: the copy it edits, what reaches the open
//! document and when, and the tools it is offered.

use std::sync::Arc;

use craft_assist::Tools;
use craft_assist::{Change, Workspace};
use pdfcraft_assist::{OFFERED, PdfWorkspace};
use pdfcraft_automation::{tool_risk, tools};
use pdfcraft_engine::{DocId, Edit, Session};
use serde_json::{Value, json};

fn pdf(text: &str) -> Arc<Vec<u8>> {
    let doc = pdfcraft_create::from_text("Test", text, (612.0, 792.0), 12.0).expect("a text page");
    Arc::new(pdfcraft_cos::write_full(&doc, &pdfcraft_cos::SaveOptions::default()).expect("serialised"))
}

fn open(text: &str) -> (Session, DocId) {
    let mut session = Session::new();
    let id = session.open("test.pdf", None, pdf(text), None).expect("opens");
    (session, id)
}

/// What a read tool says the document holds.
fn text_of(session: &mut Session, id: DocId) -> String {
    let mut draft = PdfWorkspace::new(session, id).draft().expect("a copy");
    let result = draft.call("text_extract", &json!({}));
    result.to_string()
}

fn is_error(result: &Value) -> bool {
    result.get("isError").and_then(Value::as_bool).unwrap_or(false)
}

#[test]
fn an_edit_on_the_copy_reaches_the_document_only_when_accepted_and_undoes_in_one_step() {
    let (mut session, id) = open("The quick brown fox");
    let mut ws = PdfWorkspace::new(&mut session, id);
    let mut draft = ws.draft().expect("a copy");
    let result = draft.call("text_replace", &json!({"find": "quick", "replace": "slow"}));
    assert!(!is_error(&result), "{result}");
    let changes = ws.changes(&mut draft);
    assert_eq!(changes.len(), 1, "one tool call that changed the copy is one line: {changes:?}");

    // Nothing has reached the open document yet.
    assert!(text_of(&mut session, id).contains("quick"));

    let mut ws = PdfWorkspace::new(&mut session, id);
    ws.accept(draft, "Assistant: slower fox").expect("accepted");
    let after = text_of(&mut session, id);
    assert!(after.contains("slow") && !after.contains("quick"), "{after}");

    session.undo(id).expect("one undo");
    let undone = text_of(&mut session, id);
    assert!(undone.contains("quick") && !undone.contains("slow"), "one undo step returns the original: {undone}");
}

#[test]
fn a_copy_holds_the_edits_not_yet_saved() {
    let (mut session, id) = open("Plain page");
    session.apply(id, Edit::SetInfo { key: "Title".into(), value: "Unsaved title".into() }).expect("edit");
    let mut draft = PdfWorkspace::new(&mut session, id).draft().expect("a copy");
    let info = draft.call("doc_info", &json!({})).to_string();
    assert!(info.contains("Unsaved title"), "{info}");
}

#[test]
fn a_document_that_moved_on_refuses_the_proposal() {
    let (mut session, id) = open("Some words here");
    let mut draft = PdfWorkspace::new(&mut session, id).draft().expect("a copy");
    draft.call("text_replace", &json!({"find": "words", "replace": "letters"}));
    // The person edits while the assistant works.
    session.apply(id, Edit::SetInfo { key: "Title".into(), value: "Changed meanwhile".into() }).expect("edit");
    let refused = PdfWorkspace::new(&mut session, id).accept(draft, "Assistant: x");
    assert!(refused.is_err(), "the assistant's result must not overwrite newer edits");
    assert!(text_of(&mut session, id).contains("words"));
}

#[test]
fn a_run_that_changed_nothing_proposes_nothing() {
    let (mut session, id) = open("Nothing to see");
    let mut ws = PdfWorkspace::new(&mut session, id);
    let mut draft = ws.draft().expect("a copy");
    draft.call("text_find", &json!({"query": "Nothing"}));
    assert!(!draft.is_edited());
    let changes: Vec<Change> = ws.changes(&mut draft);
    assert!(changes.is_empty());
}

#[test]
fn the_model_cannot_reach_other_documents_or_the_disk() {
    let (mut session, id) = open("Words");
    let mut draft = PdfWorkspace::new(&mut session, id).draft().expect("a copy");
    for name in ["doc_open", "doc_save", "doc_close", "doc_print", "sign_document", "js_run", "command_run"] {
        assert!(is_error(&draft.call(name, &json!({"path": "/etc/passwd"}))), "{name} must not run");
    }
    // The copy is addressed implicitly: no tool lists `doc`, so no call can name another document.
    for def in draft.list() {
        let props = def.pointer("/inputSchema/properties").and_then(Value::as_object);
        assert!(props.is_none_or(|p| !p.contains_key("doc")), "{def}");
    }
}

#[test]
fn every_offered_tool_exists_and_touches_only_the_document() {
    let all = tools();
    for (name, _) in OFFERED {
        let def = all.iter().find(|t| t.name == *name).unwrap_or_else(|| panic!("{name} is not a PdfCraft tool"));
        let risk = tool_risk::risk(def);
        for key in ["reads_disk", "writes_disk", "network", "print", "sign", "other_program", "runs_commands", "ui_only"] {
            assert_eq!(risk[key], json!(false), "{name} is offered to the assistant but is marked {key}");
        }
    }
}

#[test]
fn there_is_nothing_to_copy_without_an_open_document() {
    let (session, _) = open("x");
    assert!(PdfWorkspace::refusal(&session, DocId(9999)).is_some());
}

#[test]
fn a_long_selection_is_cut_and_the_chip_says_how_much_is_sent() {
    use pdfcraft_assist::{MAX_SELECTION_CHARS, selection_chip};
    assert!(selection_chip("  \n ", |_| String::new()).is_none(), "blank text sends nothing");
    let long = "é".repeat(MAX_SELECTION_CHARS + 50);
    let chip = selection_chip(&long, |n| n.to_string()).expect("a chip");
    assert_eq!(chip.text.chars().count(), MAX_SELECTION_CHARS, "multi-byte text is cut on a character");
    assert_eq!(chip.label, MAX_SELECTION_CHARS.to_string(), "the label counts what is sent, not what was selected");
}

#[test]
fn a_proposed_link_shows_where_it_goes() {
    let (mut session, id) = open("Click here for the offer");
    let mut ws = PdfWorkspace::new(&mut session, id);
    let mut draft = ws.draft().expect("a copy");
    let reply = draft.call("link_add", &json!({"page": 1, "rect": [72, 700, 200, 720], "url": "https://example.org/offer"}));
    assert!(!is_error(&reply), "{reply}");
    let changes: Vec<Change> = ws.changes(&mut draft);
    assert!(changes.iter().any(|c| c.summary.contains("https://example.org/offer")), "{changes:?}");
}
