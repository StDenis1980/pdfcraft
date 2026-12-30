//! The tools the assistant may use, and what each one is allowed to do without asking.

use craft_assist::Policy;
use craft_mcp_server::Effect;

/// Every tool the assistant is offered, with its effect. A tool that is not here does not exist
/// for the model: nothing that opens, saves, exports, prints, signs, runs scripts or reads a file.
///
/// `Edits` run on the copy and reach the document only if the person accepts the proposal.
/// `Replaces` ask first, because what they remove cannot be brought back from the copy.
pub const OFFERED: &[(&str, Effect)] = &[
    // Reading.
    ("doc_info", Effect::ReadOnly),
    ("text_extract", Effect::ReadOnly),
    ("text_find", Effect::ReadOnly),
    ("text_lines", Effect::ReadOnly),
    ("text_paragraphs", Effect::ReadOnly),
    ("text_styles", Effect::ReadOnly),
    ("text_fonts", Effect::ReadOnly),
    ("text_word_count", Effect::ReadOnly),
    ("page_images", Effect::ReadOnly),
    ("object_list", Effect::ReadOnly),
    ("content_list", Effect::ReadOnly),
    ("bookmark_list", Effect::ReadOnly),
    ("bookmark_suggest", Effect::ReadOnly),
    ("comment_list", Effect::ReadOnly),
    ("link_list", Effect::ReadOnly),
    ("form_fields", Effect::ReadOnly),
    ("doc_hidden_info", Effect::ReadOnly),
    ("accessibility_check", Effect::ReadOnly),
    ("accessibility_tags", Effect::ReadOnly),
    ("accessibility_figures", Effect::ReadOnly),
    ("accessibility_find_untagged", Effect::ReadOnly),
    // Text.
    ("text_edit", Effect::Edits),
    ("text_replace", Effect::Edits),
    ("page_add_text", Effect::Edits),
    ("content_delete", Effect::Edits),
    // Pages.
    ("page_rotate", Effect::Edits),
    ("page_move", Effect::Edits),
    ("page_reverse", Effect::Edits),
    ("page_duplicate", Effect::Edits),
    ("page_insert_blank", Effect::Edits),
    ("page_number", Effect::Edits),
    ("page_delete", Effect::Replaces),
    // Document information.
    ("doc_set_info", Effect::Edits),
    ("doc_header_footer", Effect::Edits),
    // Bookmarks.
    ("bookmark_add", Effect::Edits),
    ("bookmark_rename", Effect::Edits),
    ("bookmark_move", Effect::Edits),
    ("bookmark_set_page", Effect::Edits),
    ("bookmark_from_text_styles", Effect::Edits),
    ("bookmark_from_structure", Effect::Edits),
    ("bookmark_delete", Effect::Replaces),
    // Comments and links.
    ("comment_edit", Effect::Edits),
    ("comment_reply", Effect::Edits),
    ("comment_set_status", Effect::Edits),
    ("comment_delete", Effect::Replaces),
    ("link_add", Effect::Edits),
    ("link_edit", Effect::Edits),
    ("links_from_urls", Effect::Edits),
    ("link_delete", Effect::Replaces),
    // Forms.
    ("form_fill", Effect::Edits),
    ("form_detect_fields", Effect::Edits),
    ("form_add_field", Effect::Edits),
    ("form_set_props", Effect::Edits),
    ("form_reset", Effect::Replaces),
    ("form_delete_field", Effect::Replaces),
    // Accessibility.
    ("accessibility_set_alt", Effect::Edits),
    ("accessibility_autotag_apply", Effect::Edits),
    // Marking text for removal is a proposal; applying the marks removes it for good.
    ("redact_mark", Effect::Edits),
    ("redact_apply", Effect::Replaces),
];

/// The tools that see only what the person selected: with no "whole document" chip, these are
/// the only reading tools offered. `doc_info` says how many pages there are and what the file is
/// called, not what it says.
const SELECTION_READS: &[&str] = &["doc_info"];

/// What the assistant may do without asking. Everything not in [`OFFERED`] is hidden by never
/// being listed; the names below are refused again if a model asks for them anyway.
pub fn policy() -> Policy {
    let mut policy = Policy::default();
    policy.selection_reads.extend(SELECTION_READS.iter().map(|n| n.to_string()));
    for hidden in [
        "doc_open",
        "doc_save",
        "doc_close",
        "doc_combine",
        "doc_split",
        "doc_print",
        "doc_protect",
        "doc_unprotect",
        "sign_document",
        "command_run",
        "command_batch",
        "js_run",
        "action_run",
    ] {
        policy.hidden.insert(hidden.to_string());
    }
    policy
}

/// Who the assistant works for, for its system prompt. `language` is the interface language's
/// English name (replies use it).
pub fn app_info(language: &str) -> craft_assist::AppInfo {
    craft_assist::AppInfo { name: "Tinta PDF".into(), language: language.into() }
}

/// The longest selection sent as a context chip, in characters.
pub const MAX_SELECTION_CHARS: usize = 20_000;

/// The context chip of selected text: what the person sees is what is sent. `label` is the
/// translated "Selection: {n} characters" line made by the caller.
pub fn selection_chip(selected: &str, label: impl FnOnce(usize) -> String) -> Option<craft_assist::Chip> {
    if selected.trim().is_empty() {
        return None;
    }
    let total = selected.chars().count();
    let text: String = selected.chars().take(MAX_SELECTION_CHARS).collect();
    Some(craft_assist::Chip { label: label(total.min(MAX_SELECTION_CHARS)), text })
}
