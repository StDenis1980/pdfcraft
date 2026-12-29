//! The built-in assistant of Tinta PDF.
//!
//! `craft-assist` runs the conversation with the model and drives a tool table over a copy of the
//! document. This crate is the PDF side of it: [`PdfDraft`] is that copy (a headless
//! [`Automation`] holding one document, offering a vetted subset of PdfCraft's tools), and
//! [`PdfWorkspace`] makes the copy from the open document, describes what the assistant changed
//! and applies the result to the open document as one undo step.
//!
//! Nothing here touches the disk: the copy lives in memory and the tools offered read and edit
//! only that document (no open, save, export, print, sign, script or file-reading tool is
//! offered). The assistant prepares; the person saves.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod draft;
mod tools;
mod workspace;

pub use draft::PdfDraft;
pub use tools::{MAX_SELECTION_CHARS, OFFERED, app_info, policy, selection_chip};
pub use workspace::PdfWorkspace;
