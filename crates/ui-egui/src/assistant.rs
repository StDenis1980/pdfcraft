//! The built-in assistant's side panel and settings section (experimental, off until the person
//! turns it on in Preferences › AI Integrations). The logic is `craft-assist`, Tinta PDF's adapter
//! is `pdfcraft-assist`; this file draws them and applies what the person decided.

use craft_assist::{Ask, AssistSettings, Assistant, ErrorKind, Session, Status, Update};
use craft_assist_ui::{
    AssistPanel, ConsentAction, Destination, Look, Palette, PanelAction, PanelView, ProposalAction, SettingsSection, consent_card,
};
use pdfcraft_assist::{PdfDraft, PdfWorkspace, app_info, policy, selection_chip};
use pdfcraft_engine::DocId;

use crate::PdfCraftApp;

/// What the assistant keeps between frames.
#[derive(Default)]
pub struct AssistState {
    assistant: Option<Assistant>,
    panel: AssistPanel,
    /// The request in progress and the document it was made on: the proposal goes back to that
    /// document even if the person has switched tabs since.
    session: Option<(DocId, Session<PdfDraft>)>,
    /// A request waiting for the person's consent to send text to the provider.
    consent: Option<Ask>,
    /// The pass the panel was last drawn in, to focus the request line when it opens.
    last_pass: u64,
    /// The egui pass in which the panel opened: the request line asks for focus in every call of it.
    focus_pass: u64,
    /// The egui pass the panel body last ran in, and how many times in it.
    body_pass: u64,
    body_calls: u8,
    /// The selection the chips were made for.
    chips_for: Option<String>,
}

impl AssistState {
    /// Forgets the loaded settings, so the next use reads the file again (Preferences saved them).
    pub(crate) fn reload(&mut self) {
        self.assistant = None;
    }

    fn assistant(&mut self) -> Option<&mut Assistant> {
        if self.assistant.is_none() {
            self.assistant = load();
        }
        self.assistant.as_mut()
    }
}

/// The assistant as the person saved it: the settings file shared by every Tinta app, the key in
/// the system keychain.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load() -> Option<Assistant> {
    let path = craft_assist::settings::default_path()?;
    let settings = AssistSettings::load(&path).unwrap_or_default();
    Some(Assistant::with_https(settings, std::sync::Arc::new(craft_assist::settings::OsKeyring::new())))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn load() -> Option<Assistant> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn save(assistant: &Assistant) {
    if let Some(path) = craft_assist::settings::default_path() {
        // A failed save leaves the old file; the next change tries again.
        let _ = assistant.settings.save(&path);
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn save(_: &Assistant) {}

pub(crate) fn tr(s: &str) -> String {
    crate::i18n::t(s).to_string()
}

/// A line of explanation, drawn by the framework so the panel's two passes keep their ids apart.
fn note(ui: &mut egui::Ui, text: &str) {
    use craft::ui::contract::Show;
    craft::ui::display::Text::new(tr(text)).show(ui);
}

pub(crate) fn palette(ui: &egui::Ui) -> Palette {
    Palette::from_visuals(ui.visuals())
}

/// The assistant's panel: the conversation, the proposal and the request line.
pub(crate) fn panel(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    use craft::ui::contract::ShowContainer;
    // The dock measures the body before drawing it, in the same `Ui`: the framework's stack keeps
    // the two passes' widget ids apart.
    craft::ui::layout_components::Stack::new().fill_width().show(ui, |ui, _| {
        // The assistant's parts are plain egui widgets, which take their ids from their place: the
        // calls that measure and the one that draws would claim the same ones. The host measures
        // in several sizing passes right after it opens and draws in one: only the measuring
        // calls are numbered (from 1 in the egui pass), the drawing call is always 0, so the
        // drawn widgets keep their ids from pass to pass and a focused field stays focused.
        let call = if ui.is_sizing_pass() {
            let pass = ui.ctx().cumulative_pass_nr();
            let call = if app.assist.body_pass == pass { app.assist.body_calls.saturating_add(1) } else { 1 };
            app.assist.body_pass = pass;
            app.assist.body_calls = call;
            call
        } else {
            0
        };
        ui.push_id(("assistant-panel", call), |ui| {
            themed(ui);
            panel_body(app, ui);
        });
    });
}

/// egui's own widgets (the request field, checkbox, buttons) take their colours from the visuals,
/// which the craft theme does not drive: set the ones the assistant's widgets use from the tokens.
fn themed(ui: &mut egui::Ui) {
    use craft::ui::style::rgba_color;
    let c = craft::ui::runtime::env::Env::of(ui).tokens.color;
    let v = ui.visuals_mut();
    v.override_text_color = Some(rgba_color(c.text.normal));
    // The assistant's cards take their fill, border and status colours from these.
    v.panel_fill = rgba_color(c.surface.panel);
    v.widgets.noninteractive.bg_stroke.color = rgba_color(c.line.border);
    v.warn_fg_color = rgba_color(c.status.warn.fg);
    v.error_fg_color = rgba_color(c.status.bad.fg);
    v.extreme_bg_color = rgba_color(c.surface.control);
    v.hyperlink_color = rgba_color(c.accent.text);
    v.selection.bg_fill = rgba_color(c.accent.soft);
    v.selection.stroke = egui::Stroke::new(1.0, rgba_color(c.accent.on_soft));
    v.widgets.noninteractive.fg_stroke.color = rgba_color(c.text.normal);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.fg_stroke.color = rgba_color(c.text.normal);
        w.bg_stroke.color = rgba_color(c.line.control_edge);
    }
    v.widgets.inactive.weak_bg_fill = rgba_color(c.surface.control);
    v.widgets.inactive.bg_fill = rgba_color(c.surface.control);
}

fn panel_body(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let look = Look { tr: &tr, palette: palette(ui) };
    let pass = ui.ctx().cumulative_pass_nr();
    if app.assist.last_pass + 1 < pass {
        app.assist.focus_pass = pass;
        app.assist.chips_for = None;
    }
    // The host measures the body and then draws it in the same pass, and a focus request is used
    // up by the first call: ask again in the second, or the drawn field never gets it.
    if app.assist.focus_pass == pass {
        app.assist.panel.prompt.focus();
    }
    app.assist.last_pass = pass;
    if app.assist.assistant().is_none() {
        note(ui, "The built-in assistant is not available in the web version.");
        return;
    }
    if !app.assist.assistant.as_ref().is_some_and(|a| a.settings.enabled) {
        note(ui, "The built-in assistant is off. Turn it on, choose a connection and a model in Preferences › AI Integrations.");
        return;
    }
    poll(app, &look);
    refresh_chips(app);
    let mut consent_action = None;
    if app.assist.consent.is_some()
        && let Some(assistant) = app.assist.assistant.as_ref()
        && let Some(conn) = assistant.settings.active_connection()
    {
        consent_action = consent_card(ui, &look, &conn.label, &conn.endpoint, None, false);
    }
    let destination = match app.assist.assistant.as_ref().and_then(|a| a.settings.active_connection()) {
        Some(c) => Destination { label: c.label.clone(), local: c.is_local() },
        None => Destination::default(),
    };
    let action = {
        let session = app.assist.session.as_ref().map(|(_, s)| s);
        let view = PanelView {
            destination: &destination,
            status: session.map(|s| s.status()),
            proposal: session.and_then(|s| s.proposal()).map(|p| (p.reply.as_str(), p.changes.as_slice())),
        };
        app.assist.panel.show(ui, &look, &view)
    };
    if let Some(a) = consent_action {
        consent(app, a);
    }
    if let Some(action) = action {
        act(app, &look, action);
    }
}

/// Advances a running request and records what it found.
fn poll(app: &mut PdfCraftApp, look: &Look<'_>) {
    let AssistState { session, panel, assistant, .. } = &mut app.assist;
    let Some((doc, session)) = session.as_mut() else { return };
    if !session.is_busy() {
        return;
    }
    let mut ws = PdfWorkspace::new(&mut app.session, *doc);
    let update = session.poll(&mut ws, &|_| false);
    match update {
        Update::Working | Update::Approval => {}
        Update::Proposal => panel.record(look, session.status(), true),
        Update::Answered | Update::Cancelled | Update::Failed(_) => panel.record(look, session.status(), false),
        Update::Applied => {
            panel.record(look, session.status(), false);
            panel.note(tr("Changes applied as one undo step."));
        }
    }
    if let Status::Done(outcome) = session.status()
        && !matches!(update, Update::Working | Update::Approval)
        && let Some(a) = assistant.as_mut()
    {
        a.record_usage(outcome.usage);
        save(a);
    }
}

/// The chip of the text selected in the active document, so the person sees what is sent.
fn refresh_chips(app: &mut PdfCraftApp) {
    if app.assist.session.as_ref().is_some_and(|(_, s)| s.is_busy()) {
        return;
    }
    let selected = app.active_ids().and_then(|(index, _)| app.views.get(index)).and_then(|v| v.selected_text()).unwrap_or_default();
    if app.assist.chips_for.as_deref() == Some(selected.as_str()) {
        return;
    }
    app.assist.panel.prompt.chips =
        selection_chip(&selected, |n| crate::i18n::trn(crate::i18n::current(), n as u64, "Selection: {n} character", "Selection: {n} characters"))
            .into_iter()
            .collect();
    app.assist.chips_for = Some(selected);
}

fn start(app: &mut PdfCraftApp, ask: Ask) {
    let Some((_, doc)) = app.active_ids() else {
        app.assist.panel.note(tr("Open a document first."));
        return;
    };
    let AssistState { assistant, session, panel, consent, .. } = &mut app.assist;
    let Some(assistant) = assistant.as_ref() else { return };
    let mut ws = PdfWorkspace::new(&mut app.session, doc);
    let lang = crate::i18n::english_name_for_code(crate::i18n::current().code()).to_string();
    match Session::start(assistant, &mut ws, app_info(&lang), policy(), &ask, &tr("Assistant")) {
        Ok(s) => *session = Some((doc, s)),
        Err(e) if e.kind == ErrorKind::ConsentNeeded => *consent = Some(ask),
        Err(e) => {
            let text = if e.message.is_empty() { tr(e.summary()) } else { format!("{} {}", tr(e.summary()), e.message) };
            panel.note(text);
        }
    }
}

fn consent(app: &mut PdfCraftApp, action: ConsentAction) {
    let ask = app.assist.consent.take();
    if action != ConsentAction::Allow {
        return;
    }
    if let Some(assistant) = app.assist.assistant.as_mut()
        && let Some(conn) = assistant.settings.active_connection().cloned()
    {
        assistant.settings.grant_consent(&conn);
        save(assistant);
    }
    if let Some(ask) = ask {
        start(app, ask);
    }
}

fn act(app: &mut PdfCraftApp, look: &Look<'_>, action: PanelAction) {
    match action {
        PanelAction::Submit(ask) => start(app, ask),
        PanelAction::Refine(prompt) => {
            if let Some((_, s)) = app.assist.session.as_mut() {
                s.refine(&prompt);
            }
        }
        PanelAction::Stop => {
            if let Some((_, s)) = app.assist.session.as_mut() {
                s.stop();
            }
        }
        PanelAction::Answer(allow) => {
            if let Some((_, s)) = app.assist.session.as_mut() {
                s.answer(allow);
            }
        }
        PanelAction::Proposal(ProposalAction::AcceptAll) => accept(app, look),
        PanelAction::Proposal(ProposalAction::Reject) => {
            if let Some((_, s)) = app.assist.session.as_mut() {
                s.reject();
            }
            app.assist.panel.note(look.t("Changes rejected."));
        }
        PanelAction::Proposal(_) => {}
        PanelAction::Close => app.set_right(None),
    }
}

/// Applies the proposal to the document it was made on, as one undo step, and refreshes the view.
fn accept(app: &mut PdfCraftApp, look: &Look<'_>) {
    let AssistState { session, panel, .. } = &mut app.assist;
    let Some((doc, s)) = session.as_mut() else { return };
    let doc = *doc;
    let mut ws = PdfWorkspace::new(&mut app.session, doc);
    match s.accept(&mut ws) {
        Ok(()) => {
            panel.note(look.t("Changes applied as one undo step."));
            if let Some(view) = app.views.iter_mut().find(|v| v.id == doc) {
                view.invalidate_content();
            }
        }
        Err(e) => panel.note(e.message),
    }
    app.assist.chips_for = None;
}

/// The "Built-in assistant" section of Preferences › AI Integrations. `assistant` is the page's
/// own copy; it is saved when the section changed it, and the app reloads it when the window closes.
pub(crate) fn settings_section(ui: &mut egui::Ui, section: &mut SettingsSection, assistant: &mut Option<Assistant>) -> bool {
    let look = Look { tr: &tr, palette: palette(ui) };
    ui.add_space(8.0);
    ui.heading(tr("Built-in assistant (experimental)"));
    if assistant.is_none() {
        *assistant = load();
    }
    let Some(assistant) = assistant.as_mut() else {
        note(ui, "The built-in assistant is not available in the web version.");
        return false;
    };
    let changed = section.show(ui, &look, assistant);
    if changed {
        save(assistant);
    }
    changed
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;

    use crate::PdfCraftApp;

    /// Text typed right after the assistant panel opens lands in its request line, first letter included.
    #[test]
    fn text_typed_after_the_panel_opens_keeps_its_first_letter() {
        let settings = craft_assist::AssistSettings::from_json(
            r#"{"version":1,"enabled":true,"active":"x","connections":[{"id":"x","label":"Local model","kind":"open_ai_compatible","endpoint":"http://127.0.0.1:11434/v1","model":"m","needs_key":false}]}"#,
        )
        .unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
            PdfCraftApp::install_runtime(&cc.egui_ctx);
            let mut app = PdfCraftApp::new(&cc.egui_ctx);
            app.set_option(&cc.egui_ctx, "language", "en").unwrap();
            let pdf = pdfcraft_engine::Session::new().create_from_text("t", "Some words").unwrap().to_vec();
            app.open_bytes(&egui::Context::default(), "a.pdf", None, pdf).unwrap();
            app.set_option(&egui::Context::default(), "panel", "assistant").unwrap();
            app.assist.assistant =
                Some(craft_assist::Assistant::with_https(settings.clone(), std::sync::Arc::new(craft_assist::MemoryKeys::default())));
            app
        });
        h.run_steps(8);
        h.input_mut().events.push(egui::Event::Text("Привіт світ".into()));
        h.run_steps(4);
        assert_eq!(h.state().assist.panel.prompt.text, "Привіт світ");
    }
}
