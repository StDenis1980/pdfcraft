//! Tinta Office: automatic error reports, sent only with the person's consent.
//!
//! The first start of a build that can send them asks once ([`first_start`]); Preferences changes
//! the answer, shows the installation id and asks the server to delete this installation's
//! reports ([`preferences_section`]). The choice is saved with the app's settings
//! ([`ReportsPrefs`]). The desktop app does the rest through [`Hooks`]
//! (`apps/pdfcraft/src/tinta_report.rs`: writing, scrubbing and sending to
//! report.tintaoffice.com); without hooks (upstream builds, tests, the web) nothing asks or sends.

use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::BlockingOverlay;
use egui::{RichText, Ui};

use crate::PdfCraftApp;

/// The saved choice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportsPrefs {
    /// `None` until the person answered the first-start question.
    pub consent: Option<bool>,
    /// The random id reports are filed under (made by the desktop app when first allowed).
    pub install_id: String,
    /// An id whose reports the server should delete; cleared once the server confirmed.
    pub forget_pending: Option<String>,
}

/// A valid installation id: the lowercase 8-4-4-4-12 hex form.
pub fn id_ok(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups.iter().zip([8, 4, 4, 4, 12]).all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

impl ReportsPrefs {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({"consent": self.consent, "install_id": self.install_id, "forget_pending": self.forget_pending})
    }

    /// Lenient: anything malformed reads as "not asked yet" or no id.
    pub fn from_json(v: &serde_json::Value) -> Self {
        let id = |k: &str| v[k].as_str().filter(|s| id_ok(s)).map(str::to_owned);
        ReportsPrefs { consent: v["consent"].as_bool(), install_id: id("install_id").unwrap_or_default(), forget_pending: id("forget_pending") }
    }

    /// Delete this installation's reports from the server; later reports go under a new id.
    pub fn forget(&mut self) {
        if !self.install_id.is_empty() {
            self.forget_pending = Some(std::mem::take(&mut self.install_id));
        }
    }
}

/// Each frame after `logic`: follow the choice (the interface language is the second argument).
pub type Tick = Box<dyn FnMut(&mut ReportsPrefs, &str)>;
/// Each frame: send what the feedback dialog left ([`crate::tinta_feedback`]).
pub type FeedbackTick = Box<dyn FnMut(&mut crate::tinta_feedback::Feedback, &str)>;

/// What the desktop app plugs in.
pub struct Hooks {
    /// Where reports are kept, for "Open the reports folder".
    pub dir: std::path::PathBuf,
    /// The UI thread starts and ends a frame phase (the not-responding watchdog).
    pub busy: fn(),
    pub idle: fn(),
    /// Each frame after `logic`: follow the choice, make the id, start sending or deleting.
    pub tick: Tick,
    /// Sends feedback; `None` leaves the feedback dialog out.
    pub feedback: Option<FeedbackTick>,
}

/// Calls `idle` when a frame phase ends, whichever way it returns.
pub(crate) struct Busy(Option<fn()>);

impl Drop for Busy {
    fn drop(&mut self) {
        if let Some(idle) = self.0 {
            idle();
        }
    }
}

pub(crate) fn busy(app: &PdfCraftApp) -> Busy {
    let hooks = app.tinta_hooks.as_ref();
    if let Some(h) = hooks {
        (h.busy)();
    }
    Busy(hooks.map(|h| h.idle))
}

pub(crate) fn tick(app: &mut PdfCraftApp) {
    let lang = crate::i18n::current().code().to_owned();
    if let Some(h) = app.tinta_hooks.as_mut() {
        (h.tick)(&mut app.tinta_reports, &lang);
        if let Some(feedback) = h.feedback.as_mut() {
            feedback(&mut app.tinta_feedback, &lang);
        }
    }
}

pub(crate) const TITLE: &str = "Send error reports automatically?";
pub(crate) const WHAT: &str = "When the app crashes or stops responding, it can send a report so the problem gets fixed without you writing to us. A report holds the app version, the system, the language, where in the code the error happened and the last lines of the technical log. Never the text of your documents, file names, folders, e-mail addresses or passwords.";
pub(crate) const RIGHTS: &str = "Reports go to Tinta Office (report.tintaoffice.com, stored in the EU) and are deleted after 90 days. You can change this at any time in Preferences and delete your reports from the server there. Details: tintaoffice.com/aviso-legal";
pub(crate) const YES: &str = "Yes, send reports";
pub(crate) const NO: &str = "No";
pub(crate) const SECTION: &str = "Error reports";
/// The Preferences page that holds [`preferences_section`].
pub(crate) const PAGE: &str = "tinta.reports";
pub(crate) const CHECKBOX: &str = "Send error reports automatically";
pub(crate) const ID: &str = "Installation id: {id}";
pub(crate) const FORGET: &str = "Delete my reports from the server";
pub(crate) const PENDING: &str = "Deletion requested: it completes the next time the app is online.";
pub(crate) const FOLDER: &str = "Open the reports folder";

/// The question, over everything, until it is answered once. It is a framework modal layer, so the
/// window below takes no keys or shortcuts while it is up, as under any dialog.
pub(crate) fn first_start(app: &mut PdfCraftApp, ui: &mut Ui) {
    if app.tinta_hooks.is_none() || app.tinta_reports.consent.is_some() {
        return;
    }
    // The framework's modal layer holds the card, so the window below takes no keys or
    // shortcuts while the question is up, as under any dialog.
    let card = crate::tinta_consent_card::Card {
        lang: crate::i18n::current().code(),
        app: "Tinta PDF",
        accent: None,
        title: tl!(TITLE),
        yes: tl!(YES),
        no: tl!(NO),
        rights: tl!(RIGHTS),
        log: true,
    };
    let mut answer = None;
    let mut open = true;
    BlockingOverlay::new(tl!(TITLE).to_string())
        .scrim(true)
        .card(false)
        .cursor(craft::behavior::CursorIcon::Default)
        .opened(Bind::bound(&mut open))
        .show(ui, |ui, _| {
            // A bounded height, so the layer centres the card on the screen.
            ui.set_max_height(ui.ctx().content_rect().height());
            answer = crate::tinta_consent_card::contents(ui, &card);
        });
    if let Some(answer) = answer {
        app.tinta_reports.consent = Some(answer);
        app.save_settings();
    }
}

/// The section in Preferences.
pub(crate) fn preferences_section(ui: &mut Ui, app: &mut PdfCraftApp) {
    let Some(dir) = app.tinta_hooks.as_ref().map(|h| h.dir.clone()) else { return };
    let mut on = app.tinta_reports.consent == Some(true);
    if Checkbox::new(Bind::bound(&mut on)).label(tl!(CHECKBOX)).show(ui).events.committed().is_some() {
        app.tinta_reports.consent = Some(on);
        app.save_settings();
    }
    ui.label(RichText::new(tl!(WHAT)).small().weak());
    ui.label(RichText::new(tl!(RIGHTS)).small().weak());
    let p = app.tinta_reports.clone();
    if !p.install_id.is_empty() {
        ui.label(RichText::new(tl!(ID).replace("{id}", &p.install_id)).small().monospace());
    }
    ui.horizontal(|ui| {
        if ui.add_enabled(!p.install_id.is_empty(), egui::Button::new(tl!(FORGET))).clicked() {
            app.tinta_reports.forget();
        }
        if ui.button(tl!(FOLDER)).clicked() {
            let _ = std::fs::create_dir_all(&dir);
            app.open_url(&format!("file://{}", dir.display()));
        }
    });
    if p.forget_pending.is_some() {
        ui.label(RichText::new(tl!(PENDING)).small().weak());
    }
}

#[cfg(test)]
pub(crate) const STRINGS: [&str; 11] = [TITLE, WHAT, RIGHTS, YES, NO, SECTION, CHECKBOX, ID, FORGET, PENDING, FOLDER];

#[cfg(test)]
pub(crate) mod tests {
    use egui_kittest::kittest::Queryable;

    use super::*;

    fn hooks() -> Hooks {
        Hooks { dir: std::env::temp_dir().join("tinta-reports-test"), busy: || {}, idle: || {}, tick: Box::new(|_, _| {}), feedback: None }
    }

    fn harness(app: PdfCraftApp, preferences: bool) -> egui_kittest::Harness<'static, PdfCraftApp> {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
            move |ui, app: &mut PdfCraftApp| {
                if preferences {
                    preferences_section(ui, app);
                } else {
                    first_start(app, ui);
                }
            },
            app,
        );
        // The preferences row is the framework's check box, which draws with its runtime.
        PdfCraftApp::install_runtime(&h.ctx);
        h.run_steps(2);
        h
    }

    /// A document with many pages and the key that turns the page, for the tests that put a window
    /// over it.
    pub(crate) fn page_turning_harness() -> egui_kittest::Harness<'static, PdfCraftApp> {
        use pdfcraft_engine::Session;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|cc| {
            PdfCraftApp::install_runtime(&cc.egui_ctx);
            let mut app = PdfCraftApp::for_unit_tests();
            app.set_option(&cc.egui_ctx, "language", "en").unwrap();
            let text = (0..400).map(|i| format!("Line {i}")).collect::<Vec<_>>().join("\n");
            let pdf = Session::new().create_from_text("t", &text).unwrap().to_vec();
            app.open_bytes(&egui::Context::default(), "a.pdf", None, pdf).unwrap();
            app
        });
        h.run_steps(6);
        h
    }

    /// Presses Ctrl+PageDown and returns the page the first view is on afterwards.
    pub(crate) fn press_next_page(h: &mut egui_kittest::Harness<'static, PdfCraftApp>) -> usize {
        let m = egui::Modifiers::COMMAND | egui::Modifiers::CTRL;
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::Key {
                key: egui::Key::PageDown,
                physical_key: Some(egui::Key::PageDown),
                pressed,
                repeat: false,
                modifiers: m,
            });
        }
        h.run_steps(4);
        h.state().views[0].current()
    }

    /// While the question is up, keys must not reach the document under it: the mouse is blocked
    /// by the modal, and the keyboard has to be as well.
    #[test]
    fn keys_under_the_question_do_not_turn_the_page() {
        let mut h = page_turning_harness();
        let moved = press_next_page(&mut h);
        assert!(moved > 0, "the key turns the page when nothing is open");
        h.state_mut().tinta_hooks = Some(hooks());
        h.run_steps(3);
        assert!(h.query_all_by_label(TITLE).next().is_some(), "the question is up");
        assert_eq!(press_next_page(&mut h), moved, "a key turned the page under the question");
    }

    /// The question is answered from the keyboard: Esc does not dismiss it unanswered, Tab reaches
    /// the buttons and Enter presses the one with the focus.
    #[test]
    fn the_question_is_answered_from_the_keyboard() {
        let mut app = PdfCraftApp::for_unit_tests();
        app.tinta_hooks = Some(hooks());
        let mut h = harness(app, false);
        let press = |h: &mut egui_kittest::Harness<'static, PdfCraftApp>, key: egui::Key| {
            for pressed in [true, false] {
                h.input_mut().events.push(egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            h.run_steps(3);
        };
        press(&mut h, egui::Key::Escape);
        assert!(h.state().tinta_reports.consent.is_none() && h.query_all_by_label(TITLE).next().is_some(), "Esc leaves it unanswered");
        // The first focus is on the title, which answers nothing: an Enter right after the window
        // appears neither consents nor refuses.
        press(&mut h, egui::Key::Enter);
        assert!(h.state().tinta_reports.consent.is_none(), "Enter at once answers nothing");
        press(&mut h, egui::Key::Tab);
        press(&mut h, egui::Key::Tab);
        press(&mut h, egui::Key::Enter);
        assert!(h.state().tinta_reports.consent.is_some(), "Tab to a button then Enter answered it");
    }

    #[test]
    fn the_first_start_asks_once_and_never_without_hooks() {
        let mut app = PdfCraftApp::for_unit_tests();
        app.tinta_hooks = Some(hooks());
        let mut h = harness(app, false);
        assert!(h.query_all_by_label(TITLE).next().is_some(), "the question is up");
        h.get_by_label(YES).click();
        h.run_steps(2);
        assert_eq!(h.state().tinta_reports.consent, Some(true));
        assert!(h.query_by_label(TITLE).is_none());
        let h = harness(PdfCraftApp::for_unit_tests(), false);
        assert!(h.query_by_label(TITLE).is_none());
    }

    /// The answer reaches the settings file as soon as it is given, not at the next autosave, so a
    /// crash or a killed process right after "No" does not bring the question back.
    #[test]
    fn the_answer_is_written_to_the_settings_file_at_once() {
        let dir = std::env::temp_dir().join(format!("pdfcraft-report-answer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = PdfCraftApp::for_unit_tests();
        app.tinta_hooks = Some(hooks());
        let options = craft::settings::OpenOptions::new(craft::settings::Location::Dir(dir.clone()));
        app.attach_settings(crate::app::settings::Store::open_with(options).0);
        let mut h = harness(app, false);
        let on_disk = || {
            std::fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                .any(|text| text.contains("\"consent\":false") || text.contains("\"consent\": false") || text.contains("consent&quot;:false"))
        };
        assert!(!on_disk(), "nothing answered yet");
        h.get_by_label(NO).click();
        h.run_steps(2);
        assert!(on_disk(), "the refusal is in the settings file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preferences_turn_reports_off_and_ask_for_deletion() {
        let mut app = PdfCraftApp::for_unit_tests();
        app.tinta_hooks = Some(hooks());
        app.tinta_reports = ReportsPrefs { consent: Some(true), install_id: "0f8fad5b-d9cb-469f-a165-70867728950e".into(), forget_pending: None };
        let mut h = harness(app, true);
        h.get_by_label(CHECKBOX).click();
        h.run_steps(2);
        assert_eq!(h.state().tinta_reports.consent, Some(false));
        h.get_by_label(FORGET).click();
        h.run_steps(2);
        assert_eq!(h.state().tinta_reports.forget_pending.as_deref(), Some("0f8fad5b-d9cb-469f-a165-70867728950e"));
        assert!(h.state().tinta_reports.install_id.is_empty());
        let _ = h.get_by_label(PENDING);
    }

    #[test]
    fn the_choice_survives_a_restart_and_bad_values_read_as_not_asked() {
        let mut app = PdfCraftApp::for_unit_tests();
        app.tinta_reports = ReportsPrefs { consent: Some(false), install_id: "0f8fad5b-d9cb-469f-a165-70867728950e".into(), forget_pending: None };
        let mut b = PdfCraftApp::for_unit_tests();
        b.apply_settings(&app.settings_snapshot());
        assert_eq!(b.tinta_reports, app.tinta_reports);
        let bad = ReportsPrefs::from_json(&serde_json::json!({"consent": "yes", "install_id": "../x", "forget_pending": 3}));
        assert_eq!(bad, ReportsPrefs::default());
    }

    /// Every string is translated in the Tinta Office languages: by this fork's own rows, or by
    /// craft-i18n when the string is a common one (such as "No").
    #[test]
    fn every_string_is_translated() {
        let rows = include_str!("i18n/tinta.tsv");
        let has_row = |text: &str, lead: &str, s: &str| {
            text.lines().any(|l| {
                let mut c = l.split('\t');
                c.next() == Some(lead) && c.next() == Some(s) && c.next().is_some_and(|t| !t.trim().is_empty())
            })
        };
        for lang in ["es", "ca", "ca-valencia", "gl", "eu", "uk", "fr", "de", "it", "pl", "pt-br", "pt-pt", "ru"] {
            let catalogs = crate::i18n::Lang::from_code(lang).map(|l| l.catalog_texts().collect::<Vec<_>>()).unwrap_or_default();
            for s in STRINGS {
                let found = has_row(rows, lang, s) || catalogs.iter().any(|text| has_row(text, "", s));
                assert!(found || !crate::i18n::catalogs_embedded(), "{lang}: {s:?}");
            }
        }
    }
}
