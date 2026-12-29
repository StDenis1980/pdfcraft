//! Tinta Office: Preferences › AI Integrations › Connect an AI assistant. One click adds this app's MCP server to
//! the settings of Claude or Cursor, after showing what will change; the file is copied first
//! (`craft-agent-connect`). Where that can't be done, the same entry is offered to copy.
//!
//! Only the person's own click connects: a click an agent sends through the control channel does
//! nothing here, so an agent can't add itself.

use std::path::{Path, PathBuf};

use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::contract::{Politeness, Props as _, Show as _};
use craft::ui::display::{Shade, Text};
use craft::ui::notices::{Notice, NoticeLayout};
use craft::ui::runtime::env::Label;
use craft_agent_connect::{Change, Client, Env, Error, Os, Plan, ServerSpec};

/// The entry name in the assistant's settings.
const SERVER_NAME: &str = "tinta-pdf";

/// The MCP server entry: `cli mcp` with the agent folders as its roots, both flags always given.
pub(super) fn server_spec(cli: &Path, read: Option<&Path>, write: Option<&Path>) -> Option<ServerSpec> {
    let (read, write) = (read?, write?);
    Some(ServerSpec {
        name: SERVER_NAME.into(),
        command: cli.to_path_buf(),
        args: vec![
            "mcp".into(),
            "--automation-read-root".into(),
            read.to_string_lossy().into_owned(),
            "--automation-write-root".into(),
            write.to_string_lossy().into_owned(),
        ],
    })
}

/// The CLI that sits beside the running app, when there is one the assistant could start.
pub(super) fn cli_beside_app() -> Option<PathBuf> {
    // A Flatpak's files are not visible to an assistant outside the sandbox.
    if std::env::var_os("FLATPAK_ID").is_some() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let cli = exe.with_file_name(if cfg!(windows) { "pdfcraft-cli.exe" } else { "pdfcraft-cli" });
    cli.is_file().then_some(cli)
}

/// What the page remembers between frames.
#[derive(Clone, Default)]
struct State {
    /// The change the person is looking at.
    plan: Option<(Client, Plan)>,
    /// The last result, to show under the buttons.
    note: Option<(Tone, String)>,
}

/// The section: the assistants found on this computer, and the entry to copy. `folders` are the
/// agent folders, `cli` the CLI beside the app.
pub(super) fn section(ui: &mut egui::Ui, folders: &craft::control::agents::AgentFolders, cli: Option<&Path>) {
    let id = egui::Id::unique("pdfcraft-connect-assistant");
    let mut state = ui.ctx().data(|d| d.get_temp::<State>(id)).unwrap_or_default();
    // A click an agent's input sends may not change anything here.
    let injected = crate::agent_scope::confined();

    Text::new(tl!("Connect an AI assistant")).show(ui);
    let spec = cli.and_then(|cli| server_spec(cli, folders.read.as_deref(), folders.write.as_deref()));
    let (Some(spec), Some(env)) = (spec, Env::from_process()) else {
        Text::new(tl!("This installation can't be connected from here: the assistant needs the pdfcraft-cli program beside the app and an agent folder. See the guide on tintaoffice.com."))
            .shade(Shade::Muted)
            .show(ui);
        ui.ctx().data_mut(|d| d.insert_temp(id, state));
        return;
    };
    Text::new(tl!("Tinta PDF adds itself to the assistant's settings. The assistant then opens and saves files only in the agent folders below. Restart the assistant afterwards."))
        .shade(Shade::Muted)
        .show(ui);

    for client in Client::ALL.into_iter().filter(|c| craft_agent_connect::is_installed(*c, &env)) {
        let label = crate::i18n::fmt(tl!("Connect {assistant}…"), &[("assistant", client.name())]);
        if Button::new(Label::from(label)).show(ui).clicked() && !injected {
            let path = craft_agent_connect::config_path(client, &env);
            state.note = None;
            state.plan = match craft_agent_connect::plan(&path, &spec) {
                Ok(plan) => Some((client, plan)),
                Err(error) => {
                    state.note = Some((Tone::Bad, failure(&error)));
                    None
                }
            };
        }
    }

    if let Some((client, plan)) = state.plan.clone() {
        preview(ui, client, &plan, &mut state, injected);
    }
    if let Some((tone, text)) = &state.note {
        Notice::new(*tone, Label::from(text.clone())).layout(NoticeLayout::Inline).announce(Politeness::Polite).show(ui);
    }
    copy_buttons(ui, &spec, env.os);
    ui.ctx().data_mut(|d| d.insert_temp(id, state));
}

fn preview(ui: &mut egui::Ui, client: Client, plan: &Plan, state: &mut State, injected: bool) {
    let what = match &plan.change {
        Change::Add => tl!("Adds {server} to {file}. A copy of the file is saved first."),
        Change::Replace { .. } => tl!("Replaces the existing {server} in {file}. A copy of the file is saved first."),
        Change::Unchanged => tl!("{server} is already in {file}. Nothing to change."),
    };
    let server = plan.server.name.as_str();
    let file = plan.path.display().to_string();
    Text::new(crate::i18n::fmt(what, &[("server", server), ("file", &file)])).show(ui);
    let unchanged = plan.change == Change::Unchanged;
    let go = Button::new(tl!("Connect")).enabled(!unchanged).show(ui).clicked();
    let cancel = Button::new(tl!("Cancel")).show(ui).clicked();
    if cancel {
        state.plan = None;
    } else if go && !injected {
        state.note = Some(match plan.apply() {
            Ok(_) => {
                (Tone::Good, crate::i18n::fmt(tl!("Connected. Restart {assistant}, then ask it to work on a PDF."), &[("assistant", client.name())]))
            }
            Err(error) => (Tone::Bad, failure(&error)),
        });
        state.plan = None;
    }
}

fn failure(error: &Error) -> String {
    crate::i18n::fmt(tl!("Couldn't connect: {error}. Nothing was changed."), &[("error", &error.to_string())])
}

fn copy_buttons(ui: &mut egui::Ui, spec: &ServerSpec, os: Os) {
    if Button::new(tl!("Copy settings")).show(ui).clicked() {
        ui.ctx().copy_text(spec.snippet());
    }
    if Button::new(tl!("Copy command for Claude Code")).show(ui).clicked() {
        ui.ctx().copy_text(spec.claude_code_command(os));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_roots_are_always_given_and_missing_folders_give_no_entry() {
        let (a, b) = (Path::new("/a/in"), Path::new("/a/out"));
        let spec = server_spec(Path::new("/x/pdfcraft-cli"), Some(a), Some(b)).unwrap();
        assert!(spec.args.contains(&"--automation-read-root".to_string()));
        assert!(spec.args.contains(&"--automation-write-root".to_string()));
        assert!(server_spec(Path::new("/x/pdfcraft-cli"), None, Some(b)).is_none());
    }
}
