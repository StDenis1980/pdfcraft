//! Help ▸ Keyboard shortcuts: the framework's shortcuts dialog over the catalog the keys run on, and the keys the
//! document view handles itself (listed, not changeable: mouse and text-editing keys). Every catalog key, and the find
//! bar's Next / Previous match, can be changed; the changes are saved with the settings and reach the command input at once.

use craft::keymap::{Binding, CommandDef, Keymap, Overrides, Platform, Scopes};
use craft::menu::shortcuts::{DialogState, FixedRow, Options, Outcome, ShortcutsDialog};
use craft::text::ui::find::FindStep;
use craft::ui::runtime::commands::CommandSet;

use crate::PdfCraftApp;
use crate::commands::{COPY, SELECT_ALL};

/// The open shortcuts window: its state, the keymap it lists and how it behaves.
pub(crate) struct ShortcutsSession {
    state: DialogState,
    keymap: Keymap,
    options: Options,
    /// The interface language the keymap's labels are in.
    language: &'static str,
}

/// The keymap the window lists: the catalog the keys run on, its labels in the current interface
/// language and each command filed under the menu that lists it. The catalog itself keeps the
/// English labels, and an English label stays an alias, so search finds a command by either.
fn keymap(ctx: &egui::Context, overrides: &Overrides) -> Keymap {
    let mut defs: Vec<CommandDef> =
        crate::commands::catalog::shared_catalog(crate::commands::mac_shortcuts(ctx), crate::commands::windows_shortcuts(ctx))
            .map(|c| c.defs().iter().map(localized).collect())
            .unwrap_or_default();
    // The find bar's Next / Previous match keys belong to the framework's find bar, which reads them from the keymap, so a
    // changed chord reaches it.
    defs.extend(<FindStep as CommandSet>::defs().unwrap_or_default().iter().map(localized));
    Keymap::new(defs, Scopes::new(), Platform::of_egui(ctx.os())).with_overrides(overrides.clone())
}

/// `def` as the window shows it: labelled as the menus label it, under its menu bar path.
fn localized(def: &CommandDef) -> CommandDef {
    let mut def = def.clone();
    let english = std::mem::take(&mut def.label);
    def.label = crate::i18n::menu_label(&def.command.id, &english);
    if def.paths.is_empty()
        && let Some(menu) = crate::menus::menu_path(&def.command.id)
    {
        def.paths.push(menu.iter().map(|title| (*title).to_owned()).chain([english.clone()]).collect());
    }
    if def.label != english {
        def.aliases.push(english);
    }
    def
}

/// The keys the document view handles itself, which no catalog command binds.
fn fixed_rows(ctx: &egui::Context) -> Vec<FixedRow> {
    let mac = crate::commands::mac_shortcuts(ctx);
    let key = |s: pdfcraft_engine::commands::Shortcut| crate::commands::shortcut_text(s, mac);
    // Key names, translated where a catalog has them (not scanned as UI literals).
    let named = |k: &str| tl!(k).to_string();
    let scroll = format!("{}-{}", pdfcraft_engine::commands::Shortcut::command_name(mac), tl!("scroll"));
    let group = tl!("Document view");
    // The zoom, rotate, page, tool and find keys are catalog commands (listed above and changeable); these stay with the view.
    [
        // The find bar's own keys; its Find Next / Find Previous chords are catalog commands, listed and changeable above.
        (
            format!("{} / {}+{}", crate::i18n::key_name("Enter"), crate::i18n::key_name("Shift"), crate::i18n::key_name("Enter")),
            tl!("Next / previous match").to_string(),
        ),
        (key(COPY), tl!("Copy selected text").to_string()),
        (named("Double-click"), tl!("Select a word").to_string()),
        (crate::i18n::key_name("Esc").to_string(), tl!("Clear selection / close find").to_string()),
        (scroll, tl!("Zoom (also pinch)").to_string()),
        (format!("{} / {}", crate::i18n::key_name("Home"), crate::i18n::key_name("End")), tl!("First / last page").to_string()),
        ("← / →".to_string(), tl!("Previous / next page").to_string()),
        (crate::i18n::key_name("Space").to_string(), tl!("Hand tool while held").to_string()),
        (crate::i18n::key_name("Delete").to_string(), tl!("Delete selected pages (Organize)").to_string()),
        (key(SELECT_ALL), tl!("Select all pages (Organize)").to_string()),
    ]
    .into_iter()
    .map(|(keys, label)| FixedRow::new(group, label, keys))
    .collect()
}

impl PdfCraftApp {
    /// Opens the shortcuts window (Help ▸ Keyboard shortcuts, `help.shortcuts`). `ctx` words the fixed rows' keys.
    // PLAN: the sheet gives `open_shortcuts()`; the fixed rows' key names need the context, so callers pass it (pdf-hub-w3, pdf-chrome-w10)
    pub(crate) fn open_shortcuts(&mut self, ctx: &egui::Context) {
        let mut options = Options::default();
        options.sort_by_label = true;
        options.accept = Some(Box::new(|_: &CommandDef, binding: &Binding| {
            let chord = &binding.trigger.chord;
            if chord.mods.cmd || chord.mods.ctrl || chord.mods.alt || chord.is_function_key() {
                Ok(())
            } else {
                Err(tl!("Use a key combination with Ctrl, Alt or a function key.").to_string())
            }
        }));
        options.fixed = fixed_rows(ctx);
        // The catalog the keys run on, in the app scope; the page view's own keys are the fixed rows.
        let keymap = keymap(ctx, &self.key_overrides);
        self.shortcuts = Some(ShortcutsSession { state: DialogState::new(), keymap, options, language: crate::i18n::current().code() });
    }

    /// Shows the shortcuts window for one pass; closing it drops the session.
    pub(crate) fn show_shortcuts(&mut self, ui: &mut egui::Ui) {
        let Some(session) = self.shortcuts.as_mut() else {
            return;
        };
        let ShortcutsSession { state, keymap: listed, options, language } = session;
        options.fixed = fixed_rows(ui.ctx());
        // The interface language changed while the window is open: list the labels in the new one.
        if *language != crate::i18n::current().code() {
            *listed = keymap(ui.ctx(), listed.overrides());
            *language = crate::i18n::current().code();
        }
        let shown = ShortcutsDialog::new(listed).options(options).show(ui, state);
        let changed = matches!(shown.outcome, Some(Outcome::Changed | Outcome::Ok | Outcome::Cancel)) || !state.is_open();
        let next = changed.then(|| listed.overrides().clone());
        if !state.is_open() {
            self.shortcuts = None;
        }
        // Each edit applies at once and is saved with the settings.
        if let Some(next) = next
            && next.iter().ne(self.key_overrides.iter())
        {
            self.key_overrides = std::sync::Arc::new(next);
            self.save_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::keymap::CommandRef;

    /// The keys people use most in the document view are listed in the window, so each can be changed, and a change shows in
    /// the keys the command has.
    #[test]
    fn view_and_find_keys_are_listed_and_a_change_reaches_the_keymap() {
        let ctx = egui::Context::default();
        let mut overrides = Overrides::default();
        overrides.insert("find.next", vec!["Mod+Alt+J".into()]);
        overrides.insert("view.zoom.in", vec!["Mod+Alt+K".into()]);
        let map = keymap(&ctx, &overrides);
        for id in ["find.next", "find.previous", "view.zoom.in", "view.next_page", "view.hand_tool"] {
            assert!(map.bindable(&CommandRef::new(id)).is_some(), "{id} is listed");
        }
        for id in ["find.next", "view.zoom.in"] {
            let now = map.bindings(&CommandRef::new(id));
            let default = map.default_bindings(&CommandRef::new(id));
            assert_ne!(now, default, "{id} follows the override");
        }
    }
}
