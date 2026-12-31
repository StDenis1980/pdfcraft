//! Edit ▸ Search in folder: finds a phrase in the text of every PDF in a folder, without opening
//! them. The search runs on the host's job queue; a new search or closing the dialog cancels the
//! running one. Clicking a result opens its file.

use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use craft::host::queue::{Cancel, JobQueue, Priority, QueueOptions};
use craft::host::{PickRequest, Wake};
use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::{Shade, Spinner, Text};
use craft::ui::form::{Field, FieldGroup};
use craft::ui::layout_components::Row;
use craft::ui::notices::{Notice, NoticeLayout};
use craft::ui::patterns::form_dialogs::FormDialog;
use craft::ui::sections::{DialogRole, FooterButton};
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::Ui;
use pdfcraft_engine::folder_search::{self, Found};

use crate::PdfCraftApp;

/// Most matches one search lists, and most PDFs it reads.
const MAX_MATCHES: usize = 200;
const MAX_FILES: usize = 2_000;
/// Most matches listed for one file, and the largest file read.
const PER_FILE: usize = 5;
const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;
/// How deep folders are followed, and how many entries are looked at.
const MAX_DEPTH: usize = 32;
const MAX_ENTRIES: usize = 10_000;

/// The matches in one file.
#[derive(Clone, Debug)]
pub(crate) struct FileHits {
    pub path: PathBuf,
    pub found: Vec<Found>,
}

/// What a finished search found.
#[derive(Clone, Debug, Default)]
pub(crate) struct Outcome {
    pub files: Vec<FileHits>,
    /// PDFs that were read.
    pub searched: usize,
    /// PDFs that could not be read (damaged, or they need a password).
    pub unreadable: usize,
    /// More PDFs or matches were left when a limit was reached.
    pub more: bool,
}

/// The two entry fields.
#[derive(Clone, Default, PartialEq)]
struct Draft {
    folder: String,
    query: String,
}

pub(crate) struct FolderSearchDialog {
    id: DialogId,
    draft: Draft,
    queue: JobQueue<u64, Result<Outcome, String>>,
    serial: u64,
    wake: Wake,
    /// PDFs the running search has read.
    done: Arc<AtomicUsize>,
    running: bool,
    shown: Option<Result<Outcome, String>>,
    /// Set by the buttons, taken by [`PdfCraftApp::folder_search_pass`].
    choose_folder: bool,
    start: bool,
    open: Option<PathBuf>,
}

/// The PDFs in `folder` and below it, in name order, with how many entries were looked at; links are not followed.
fn pdfs_in(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut seen = 0usize;
    let mut stack = vec![(folder.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let mut entries: Vec<PathBuf> =
            std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?.filter_map(|e| e.ok().map(|e| e.path())).collect();
        entries.sort();
        for path in entries {
            seen += 1;
            if seen > MAX_ENTRIES {
                return Ok(found);
            }
            let Ok(meta) = path.symlink_metadata() else { continue };
            if meta.is_dir() && depth < MAX_DEPTH {
                stack.push((path, depth + 1));
            } else if meta.is_file() && path.extension().and_then(std::ffi::OsStr::to_str).is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Searches the PDFs under `folder` for `query`.
fn search(folder: &Path, query: &str, done: &AtomicUsize, wake: &Wake, cancel: &Cancel) -> Result<Outcome, String> {
    use std::io::Read as _;
    let pdfs = pdfs_in(folder)?;
    let mut outcome = Outcome::default();
    let mut total = 0usize;
    for path in pdfs {
        if cancel.is_cancelled() {
            break;
        }
        if outcome.searched >= MAX_FILES || total >= MAX_MATCHES {
            outcome.more = true;
            break;
        }
        outcome.searched += 1;
        done.store(outcome.searched, Ordering::Relaxed);
        wake.wake();
        let mut bytes = Vec::new();
        let read = std::fs::File::open(&path).and_then(|f| f.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes));
        if read.is_err() || bytes.len() as u64 > MAX_FILE_BYTES {
            outcome.unreadable += 1;
            continue;
        }
        match folder_search::search_bytes(Arc::new(bytes), query, PER_FILE, &|| !cancel.is_cancelled()) {
            Ok(found) if !found.is_empty() => {
                total += found.len();
                outcome.files.push(FileHits { path, found });
            }
            Ok(_) => {}
            Err(_) => outcome.unreadable += 1,
        }
    }
    Ok(outcome)
}

impl FolderSearchDialog {
    fn new(queue: JobQueue<u64, Result<Outcome, String>>, wake: Wake) -> Self {
        FolderSearchDialog {
            id: dialog_id("folder-search"),
            draft: Draft::default(),
            queue,
            serial: 0,
            wake,
            done: Arc::new(AtomicUsize::new(0)),
            running: false,
            shown: None,
            choose_folder: false,
            start: false,
            open: None,
        }
    }

    /// Whether a finished search is showing, or a failure to start one.
    #[cfg(test)]
    pub(crate) fn finished(&self) -> bool {
        !self.running && self.shown.is_some()
    }

    #[cfg(test)]
    pub(crate) fn outcome(&self) -> Option<&Outcome> {
        self.shown.as_ref().and_then(|r| r.as_ref().ok())
    }

    #[cfg(test)]
    pub(crate) fn set(&mut self, folder: &str, query: &str) {
        self.draft = Draft { folder: folder.to_owned(), query: query.to_owned() };
        self.start = true;
    }

    /// Starts the search the dialog's fields describe, cancelling a running one.
    fn begin(&mut self) {
        self.queue.reprioritize(|_, _| None);
        self.serial += 1;
        self.shown = None;
        self.running = true;
        let (folder, query) = (PathBuf::from(self.draft.folder.trim()), self.draft.query.trim().to_owned());
        let (done, wake) = (Arc::new(AtomicUsize::new(0)), self.wake.clone());
        self.done = done.clone();
        self.queue.submit(self.serial, Priority::VISIBLE, move |cancel: &Cancel| search(&folder, &query, &done, &wake, cancel));
    }

    /// Takes the result of the current search.
    fn receive(&mut self) {
        while let Some(finished) = self.queue.try_recv() {
            if finished.key == self.serial {
                self.running = false;
                self.shown = Some(finished.result);
            }
        }
    }
}

impl StackDialog for FolderSearchDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        self.id
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<()>> {
        let FolderSearchDialog { draft, running, shown, done, choose_folder, start, open, .. } = self;
        let ready = !draft.folder.trim().is_empty() && !draft.query.trim().is_empty() && !*running;
        let close = FooterButton::new(tl!("Close").to_string(), DialogRole::Cancel);
        let form = FormDialog::new(tl!("Search in folder").to_string(), Bind::bound(draft)).shaped(|d| d.roomy(true).buttons([close]));
        let out = form.show(ui, |ui, _, d| {
            Field::new(tl!("Folder")).show(ui, |ui, _| {
                Row::new().show(ui, |ui, _| {
                    TextField::new(tl!("Folder"), Bind::bound(&mut d.folder)).show(ui);
                    if Button::new(tl!("Choose folder…")).show(ui).clicked() {
                        *choose_folder = true;
                    }
                });
            });
            Field::new(tl!("Find")).show(ui, |ui, _| {
                Row::new().show(ui, |ui, _| {
                    let edit = TextField::new(tl!("Find"), Bind::bound(&mut d.query)).submits().show(ui);
                    let go = Button::new(tl!("Search")).enabled(ready).show(ui).clicked();
                    if ready && (go || edit.submitted) {
                        *start = true;
                    }
                });
            });
            if *running {
                Row::new().show(ui, |ui, _| {
                    Spinner::new().show(ui);
                    let n = done.load(Ordering::Relaxed);
                    Text::new(crate::i18n::fmt(tl!("Searching… {n} files read"), &[("n", &n.to_string())])).show(ui);
                });
            }
            match shown {
                Some(Err(error)) => {
                    Notice::new(Tone::Bad, error.clone()).layout(NoticeLayout::Inline).show(ui);
                }
                Some(Ok(outcome)) => {
                    let summary = if outcome.files.is_empty() {
                        crate::i18n::fmt(tl!("Nothing found in {n} files"), &[("n", &outcome.searched.to_string())])
                    } else {
                        crate::i18n::fmt(
                            tl!("Found in {found} of {n} files"),
                            &[("found", &outcome.files.len().to_string()), ("n", &outcome.searched.to_string())],
                        )
                    };
                    Text::new(summary).role(TypeRole::BodyStrong).show(ui);
                    if outcome.unreadable > 0 {
                        let n = outcome.unreadable.to_string();
                        Text::new(crate::i18n::fmt(tl!("{n} files could not be read (damaged or protected by a password)"), &[("n", &n)]))
                            .shade(Shade::Muted)
                            .show(ui);
                    }
                    if outcome.more {
                        Text::new(tl!("The search stopped at its limit: use a longer phrase or a smaller folder.").to_string())
                            .shade(Shade::Muted)
                            .show(ui);
                    }
                    if !outcome.files.is_empty() {
                        Text::new(tl!("Scanned pages without a text layer are not searched: run OCR on them first.").to_string())
                            .role(TypeRole::Caption)
                            .shade(Shade::Muted)
                            .show(ui);
                    }
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for file in &outcome.files {
                            let name = file.path.file_name().map_or_else(|| file.path.display().to_string(), |n| n.to_string_lossy().into_owned());
                            FieldGroup::new(name.clone()).show(ui, |ui, _| {
                                for hit in &file.found {
                                    let label = crate::i18n::fmt(tl!("{name}, page {page}"), &[("name", &name), ("page", &hit.page.to_string())]);
                                    Row::new().show(ui, |ui, _| {
                                        if Button::new(label.clone()).show(ui).clicked() {
                                            *open = Some(file.path.clone());
                                        }
                                        Text::new(hit.line.clone()).shade(Shade::Muted).show(ui);
                                    });
                                }
                            });
                        }
                    });
                }
                None => {}
            }
            true
        });
        out.closed.map(|_| DialogResult::Cancel)
    }
}

impl PdfCraftApp {
    /// Opens Search in folder, with its own one-lane queue on the host's jobs.
    pub(crate) fn open_folder_search(&mut self) {
        let wake = self.wake.clone();
        let queue =
            JobQueue::new(self.host.jobs_shared().clone(), wake.clone(), QueueOptions { lanes: 1, name: "folder-search", ..QueueOptions::default() });
        crate::dialogs::host::open(self, FolderSearchDialog::new(queue, wake));
    }

    /// Carries out what the open Search in folder dialog's buttons asked for and takes its results.
    pub(crate) fn folder_search_pass(&mut self, _ctx: &egui::Context) {
        let Some(dialog) = self.dialogs.get_mut::<FolderSearchDialog>() else { return };
        dialog.receive();
        let (choose, start, open) = (std::mem::take(&mut dialog.choose_folder), std::mem::take(&mut dialog.start), dialog.open.take());
        if start {
            dialog.begin();
        }
        if choose {
            self.pick_first(PickRequest::folder("search.folder").title(tl!("Choose a folder to search")), None, |app, _, dir| {
                if let Some(d) = app.dialogs.get_mut::<FolderSearchDialog>() {
                    d.draft.folder = dir.to_string_lossy().into_owned();
                }
            });
        }
        if let Some(path) = open {
            let _ = self.open_path(&path.to_string_lossy());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::host::ManualJobs;
    use egui_kittest::Harness;

    /// An app whose background jobs wait on `jobs` until the test runs them.
    fn app_on(jobs: Arc<ManualJobs>) -> PdfCraftApp {
        let info = craft::host::AppInfo { id: "pdfcraft", name: "PdfCraft", version: env!("CARGO_PKG_VERSION") };
        let host = craft::host::Host::builder(info).jobs(jobs).build();
        let (intake, _) = craft::platform::open::FileIntake::new(Wake::none());
        let clipboard = craft::platform::clipboard::Clipboard::new(craft::platform::clipboard::EventClipboard::new(|| 0, |_| Ok(0)));
        let watch = craft::platform::watch::FileWatch::new(Wake::none());
        let services = crate::AppServices::new(Wake::none(), clipboard, None, None, intake, watch);
        PdfCraftApp::with_host(Arc::new(host), services)
    }

    #[test]
    fn the_dialog_lists_the_files_that_hold_the_phrase_and_opens_one() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        let session = pdfcraft_engine::Session::new();
        std::fs::write(dir.path().join("sub/a.pdf"), &*session.create_from_text("A", "Factura Calle Alcalá 12").unwrap()).unwrap();
        std::fs::write(dir.path().join("b.pdf"), &*session.create_from_text("B", "Nothing here").unwrap()).unwrap();
        let folder = dir.path().to_string_lossy().into_owned();
        let jobs = Arc::new(ManualJobs::new());
        let build_jobs = jobs.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_eframe(move |cc| {
            crate::PdfCraftApp::install_runtime(&cc.egui_ctx);
            let mut app = app_on(build_jobs);
            app.set_option(&cc.egui_ctx, "language", "en").unwrap();
            app.run_command(&cc.egui_ctx, "edit.search_folder");
            app
        });
        h.run_steps(1);
        h.state_mut().dialogs.get_mut::<FolderSearchDialog>().expect("the dialog is open").set(&folder, "alcala");
        h.run_steps(2);
        jobs.run_all();
        h.run_steps(2);
        let dialog = h.state().dialogs.get::<FolderSearchDialog>().expect("still open");
        assert!(dialog.finished(), "the search finished");
        let outcome = dialog.outcome().expect("a result");
        assert_eq!(outcome.searched, 2);
        assert_eq!(outcome.files.len(), 1);
        assert!(outcome.files[0].path.ends_with("a.pdf"));
        assert!(outcome.files[0].found[0].line.contains("Factura"));
    }

    #[test]
    fn pdfs_are_found_in_sub_folders_and_other_files_are_left() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
        for name in ["x.pdf", "a/y.PDF", "a/b/z.pdf", "a/notes.txt"] {
            std::fs::write(dir.path().join(name), b"%PDF-").unwrap();
        }
        let found = pdfs_in(dir.path()).unwrap();
        let names: Vec<_> = found.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(!names.iter().any(|n| n.ends_with("txt")));
    }
}
