//! The open document as `craft-assist` works on it.

use craft_assist::{Change, Workspace};
use pdfcraft_engine::{DocId, Edit, Session};

use crate::draft::PdfDraft;

/// The open document of a [`Session`], for one call of the assistant: make the copy, describe the
/// difference, apply it. Built fresh for each call from a borrow of the session.
pub struct PdfWorkspace<'a> {
    session: &'a mut Session,
    doc: DocId,
}

impl<'a> PdfWorkspace<'a> {
    /// The workspace over document `doc` of `session`.
    pub fn new(session: &'a mut Session, doc: DocId) -> Self {
        Self { session, doc }
    }

    /// Why the assistant cannot work on this document, in words for the person; `None` when it can.
    pub fn refusal(session: &Session, doc: DocId) -> Option<String> {
        let Some(open) = session.get(doc) else { return Some("there is no open document".into()) };
        if let Some(reason) = &open.read_only_reason {
            return Some(format!("the document cannot be edited: {reason}"));
        }
        if open.password.is_some() {
            return Some("the assistant does not work on password-protected documents yet".into());
        }
        if open.is_signed() {
            return Some("the document is signed, and an edit would break its signature".into());
        }
        if open.info.xfa.is_some() {
            return Some("the assistant does not work on dynamic forms (XFA) yet".into());
        }
        None
    }
}

impl Workspace for PdfWorkspace<'_> {
    type Draft = PdfDraft;

    fn draft(&mut self) -> Result<PdfDraft, String> {
        if let Some(reason) = Self::refusal(self.session, self.doc) {
            return Err(reason);
        }
        let open = self.session.get(self.doc).ok_or("there is no open document")?;
        let (name, generation) = (open.name.clone(), open.edit_generation());
        // The file as Save would write it, so the copy has the edits not yet saved too.
        let bytes = self.session.save_bytes(self.doc).map_err(|e| e.to_string())?;
        PdfDraft::new(&name, bytes, generation)
    }

    fn changes(&mut self, draft: &mut PdfDraft) -> Vec<Change> {
        draft.changes()
    }

    fn accept(&mut self, draft: PdfDraft, label: &str) -> Result<(), String> {
        let open = self.session.get(self.doc).ok_or("there is no open document")?;
        if open.edit_generation() != draft.base_generation {
            return Err("The document changed while the assistant worked. Ask again so it works on the current pages.".into());
        }
        let bytes = draft.bytes()?;
        // One batch, so one undo step, named for the request.
        self.session
            .apply(self.doc, Edit::Batch { label: label.to_string(), edits: vec![Edit::ReplaceDocument { bytes }] })
            .map_err(|e| e.to_string())
    }
}
