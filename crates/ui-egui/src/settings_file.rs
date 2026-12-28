//! Tinta Office: Help ▸ Export settings / Import settings, to restore all settings after a reinstall.
//!
//! The file is the suite's `craft-settings` bundle: `{"format","version","app","settings"}` with the
//! app's [`PdfCraftSettings`] sections (layout, print, behavior, view, comment, signature, dock,
//! hotbar, keys with the custom keyboard shortcuts). PdfCraft keeps no passwords or tokens; what
//! stays on the machine is listed in [`EXCLUDED`]: the recent files and last session, per-file
//! views, pinned folders, printer setups, the comment author, saved signatures, digital IDs and
//! trusted certificates, the error-report id, and the Scan & OCR and Redact defaults (they can hold folders and search text).

use craft::host::{PickRequest, Picked};
use serde_json::{Value, json};

use crate::PdfCraftApp;
use crate::app::settings::PdfCraftSettings;

const FORMAT: &str = "craft-settings";
const VERSION: u64 = 1;
const APP: &str = "pdfcraft";
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Sections (`name`) and keys (`section.key`) that stay on this machine.
pub const EXCLUDED: &[&str] = &[
    "recent",
    "session",
    "layout.last_views",
    "layout.pinned_folders",
    "layout.pinned_folders_collapsed",
    "layout.last_update_prompt_day",
    "print.print_printers",
    "behavior.tinta_reports",
    "behavior.ocr",
    "behavior.redact_prefs",
    "view.author",
    "signature.signatures",
    "signature.sign_graphic",
    "signature.digital_ids",
    "signature.trusted",
];

/// The settings as the file holds them, `null`s included: every section, minus [`EXCLUDED`].
pub(crate) fn exportable(settings: &PdfCraftSettings) -> Result<Value, serde_json::Error> {
    let mut value = serde_json::to_value(settings)?;
    for path in EXCLUDED {
        match path.split_once('.') {
            Some((section, key)) => {
                if let Some(map) = value.get_mut(section).and_then(Value::as_object_mut) {
                    map.remove(key);
                }
            }
            None => {
                if let Some(map) = value.as_object_mut() {
                    map.remove(*path);
                }
            }
        }
    }
    Ok(value)
}

fn without_nulls(value: &mut Value) {
    if let Some(map) = value.as_object_mut() {
        map.retain(|_, v| !v.is_null());
        map.values_mut().for_each(without_nulls);
    }
}

/// The settings as a bundle file's text.
pub fn export(settings: &PdfCraftSettings) -> Result<String, serde_json::Error> {
    let mut exported = exportable(settings)?;
    without_nulls(&mut exported);
    serde_json::to_string_pretty(&json!({"format": FORMAT, "version": VERSION, "app": APP, "settings": exported}))
}

/// Reads a bundle and returns `current` with the file's values laid over it, one value at a time: a
/// key the file lacks keeps its value, and a value that does not fit keeps the current one, so one bad
/// value never costs the rest. Also returns how many values did not fit.
pub fn import(current: &PdfCraftSettings, text: &str) -> Result<(PdfCraftSettings, usize), String> {
    if text.len() > MAX_BYTES {
        return Err(tl!("This file is too large to be a settings file.").to_string());
    }
    let not_settings = || tl!("This is not a settings file.").to_string();
    let bundle: Value = serde_json::from_str(text).map_err(|_| not_settings())?;
    if bundle.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(not_settings());
    }
    if bundle.get("app").and_then(Value::as_str) != Some(APP) {
        return Err(tl!("This settings file is from another app.").to_string());
    }
    if bundle.get("version").and_then(Value::as_u64).unwrap_or(0) > VERSION {
        return Err(tl!("This settings file is from a newer version of the app.").to_string());
    }
    let mut merged = serde_json::to_value(current).map_err(|e| e.to_string())?;
    let Some(sections) = bundle.get("settings").and_then(Value::as_object) else { return Ok((current.clone(), 0)) };
    let mut skipped = 0;
    for (section, incoming) in sections {
        let Some(incoming) = incoming.as_object() else { continue };
        for (key, value) in incoming {
            let path = format!("{section}.{key}");
            if value.is_null() || EXCLUDED.contains(&path.as_str()) || EXCLUDED.contains(&section.as_str()) {
                continue;
            }
            let Some(target) = merged.get_mut(section).and_then(Value::as_object_mut) else { break };
            if !target.contains_key(key) {
                continue;
            }
            let before = target.insert(key.clone(), value.clone());
            if serde_json::from_value::<PdfCraftSettings>(merged.clone()).is_err() {
                skipped += 1;
                if let (Some(target), Some(before)) = (merged.get_mut(section).and_then(Value::as_object_mut), before) {
                    target.insert(key.clone(), before);
                }
            }
        }
    }
    Ok((serde_json::from_value(merged).unwrap_or_else(|_| current.clone()), skipped))
}

fn settings_request(request: PickRequest) -> PickRequest {
    request.filter("Settings (.json)", &["json"])
}

impl PdfCraftApp {
    /// Help ▸ Export settings: asks where, then writes the bundle.
    pub(crate) fn export_settings(&mut self) {
        let text = match export(&self.settings_snapshot()) {
            Ok(text) => text,
            Err(e) => return self.notify(e.to_string()),
        };
        self.pick_file(
            settings_request(PickRequest::save("settings").file_name("pdfcraft-settings.json")),
            None,
            move |app, _, picked| match picked {
                Picked::Saved { path, .. } => match app.host.files().write(&path, text.as_bytes(), craft::host::WriteIntent::SaveAs) {
                    Ok(_) => app.notify_fmt("Settings saved to {file}.", &[("file", &path.display().to_string())]),
                    Err(e) => app.notify_fmt("The settings could not be saved: {error}", &[("error", &e.to_string())]),
                },
                Picked::Failed(e) | Picked::Unavailable(e) => app.notify(e),
                _ => {}
            },
        );
    }

    /// Help ▸ Import settings: asks which file, then applies it.
    pub(crate) fn import_settings(&mut self) {
        self.pick_file(settings_request(PickRequest::open("settings")), None, move |app, _, picked| {
            let read = match picked {
                Picked::Paths(paths) => match paths.first() {
                    Some(p) => match std::fs::metadata(p) {
                        Ok(m) if m.len() > MAX_BYTES as u64 => Err(tl!("This file is too large to be a settings file.").to_string()),
                        Ok(_) => std::fs::read_to_string(p).map_err(|e| e.to_string()),
                        Err(e) => Err(e.to_string()),
                    },
                    None => return,
                },
                Picked::Contents(files) => match files.into_iter().next() {
                    Some((_, bytes)) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
                    None => return,
                },
                _ => return,
            };
            app.apply_settings_file(read);
        });
    }

    /// Applies a settings file's text and says how it went.
    pub(crate) fn apply_settings_file(&mut self, read: Result<String, String>) {
        match read.and_then(|text| import(&self.settings_snapshot(), &text)) {
            Ok((settings, skipped)) => {
                self.apply_settings(&settings);
                self.save_settings();
                if skipped == 0 {
                    self.notify_fmt("Settings loaded.", &[]);
                } else {
                    self.notify_fmt("Settings loaded; {n} values did not fit and were left as they were.", &[("n", &skipped.to_string())]);
                }
            }
            Err(e) => self.notify_fmt("The settings were not loaded: {error}", &[("error", &e)]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::settings::{Keys, Shortcuts};

    fn sections(value: &Value) -> Vec<String> {
        let mut keys: Vec<String> = value.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
        keys.sort();
        keys
    }

    fn keys_of(value: &Value, section: &str) -> Vec<String> {
        sections(&value[section])
    }

    /// The file holds exactly these settings. A new setting fails this test until somebody decides
    /// whether it may travel; nothing secret (a password, a sign-in token, a path, a name) may be
    /// added to the lists.
    #[test]
    fn the_file_holds_the_reviewed_settings_and_nothing_personal() {
        let mut s = PdfCraftSettings::default();
        s.layout.last_views = Some("/home/ana/payroll-secret.pdf".into());
        s.layout.pinned_folders = Some("/home/ana/folder-secret".into());
        s.recent.recent = Some("recent-secret".into());
        s.session.last_session = Some("session-secret".into());
        s.print.print_printers = Some("printer-secret".into());
        s.view.author = Some("Ana Pérez".into());
        s.behavior.tinta_reports = Some("install-id-secret".into());
        s.signature.trusted = Some(vec!["pem-secret".into()]);
        s.signature.digital_ids = Some(Vec::new());
        let text = export(&s).unwrap();
        for private in
            ["payroll-secret", "folder-secret", "recent-secret", "session-secret", "printer-secret", "Ana", "install-id-secret", "pem-secret"]
        {
            assert!(!text.contains(private), "{private} must not be exported");
        }
        let all = exportable(&PdfCraftSettings::default()).unwrap();
        assert_eq!(sections(&all), REVIEWED_SECTIONS);
        for (section, keys) in REVIEWED_KEYS {
            assert_eq!(keys_of(&all, section), *keys, "{section}");
        }
    }

    const REVIEWED_SECTIONS: [&str; 9] = ["behavior", "comment", "dock", "hotbar", "keys", "layout", "print", "signature", "view"];
    const REVIEWED_KEYS: &[(&str, &[&str])] = &[
        (
            "behavior",
            &[
                "always_default_view",
                "ask_to_lock_signatures",
                "comments_panel_closed",
                "default_page_gaps",
                "default_zoom",
                "fill_text_border",
                "fill_text_border_color",
                "fill_text_border_shape",
                "fill_text_color",
                "fill_text_size",
                "flatten_fill_sign",
                "full_screen_escape_exits",
                "full_screen_fill",
                "highlight_fields",
                "language",
                "reduce_quality",
                "right_panel_closed",
                "show_form_field_reminder",
                "show_grid",
                "show_page_boxes",
                "show_page_edge_shadows",
                "show_rulers",
                "snap_to_grid",
                "units",
            ],
        ),
        ("comment", &["comment_font_sizes", "comment_styles"]),
        ("dock", &["dock", "rail_controls_top", "rail_side"]),
        ("hotbar", &["tools"]),
        ("keys", &["shortcuts"]),
        (
            "layout",
            &[
                "animation_effects",
                "combine_columns",
                "combine_view",
                "combine_zoom",
                "default_layout",
                "default_mode",
                "invert_middle_drag",
                "organize_zoom",
                "pinned_tools",
                "reload_changed_files",
                "reopen_last_session",
                "restore_last_view",
                "scroll_speed",
                "selection_footer_percent",
                "show_secured_notice",
                "show_signature_badges",
                "system_title_bar",
                "text_links",
                "theme",
                "update_check_at_start",
            ],
        ),
        (
            "print",
            &[
                "as_image",
                "binding",
                "black_only",
                "collate",
                "comments_forms",
                "custom_scale",
                "dpi",
                "duplex",
                "grayscale",
                "print_custom_papers",
                "print_paper",
                "print_paper_overridden",
                "print_paper_size",
                "size",
            ],
        ),
        ("signature", &["actions", "custom_stamps", "javascript", "pad_coordinates", "sign_timestamp"]),
        (
            "view",
            &[
                "comment_tool_pinned",
                "custom_reading_colors",
                "date_format",
                "date_language",
                "hide_empty_highlight_hover",
                "reading_colors",
                "tinta_look",
                "ui_scale",
            ],
        ),
    ];

    #[test]
    fn a_roundtrip_restores_the_choices_and_keeps_what_stays_on_the_machine() {
        let mut overrides = craft::keymap::Overrides::default();
        overrides.insert("view.zoom_in", vec!["Mod+Shift+K".into()]);
        let mut saved = PdfCraftSettings { keys: Keys { shortcuts: Shortcuts::new(overrides) }, ..Default::default() };
        saved.behavior.show_rulers = Some(true);
        let text = export(&saved).unwrap();
        let mut here = PdfCraftSettings::default();
        here.view.author = Some("Kept".into());
        here.recent.recent = Some("kept".into());
        let (got, skipped) = import(&here, &text).unwrap();
        assert_eq!(got.keys.shortcuts.shared().get("view.zoom_in"), Some(&["Mod+Shift+K".to_string()][..]));
        assert_eq!(got.behavior.show_rulers, Some(true));
        assert_eq!(got.view.author.as_deref(), Some("Kept"));
        assert_eq!(got.recent.recent.as_deref(), Some("kept"));
        assert_eq!(skipped, 0);
    }

    #[test]
    fn a_value_that_does_not_fit_costs_only_itself_and_foreign_files_are_refused() {
        let text =
            r#"{"format":"craft-settings","version":1,"app":"pdfcraft","settings":{"behavior":{"show_rulers":"banana","highlight_fields":true}}}"#;
        let here = PdfCraftSettings::default();
        let (got, skipped) = import(&here, text).unwrap();
        assert_eq!(got.behavior.show_rulers, here.behavior.show_rulers, "the bad value keeps the current one");
        assert_eq!(got.behavior.highlight_fields, Some(true), "its neighbour is applied");
        assert_eq!(skipped, 1);
        assert!(import(&here, "not json").is_err());
        assert!(import(&here, r#"{"format":"craft-settings","version":1,"app":"gridcraft","settings":{}}"#).is_err());
        assert!(import(&here, r#"{"format":"craft-settings","version":99,"app":"pdfcraft","settings":{}}"#).is_err());
    }

    /// A file written by version 1 of the format keeps loading: this text is frozen. If a change makes it fail, keep reading
    /// the old shape (or raise the version) instead of editing the text.
    #[test]
    fn a_file_written_by_version_one_still_loads() {
        let frozen = r#"{"format":"craft-settings","version":1,"app":"pdfcraft","settings":{"keys":{"shortcuts":{"view.zoom.in":["Mod+Shift+K"]}}}}"#;
        let (got, skipped) = import(&PdfCraftSettings::default(), frozen).unwrap();
        assert_eq!(got.keys.shortcuts.shared().get("view.zoom.in"), Some(&["Mod+Shift+K".to_string()][..]));
        assert_eq!(skipped, 0);
    }
}
