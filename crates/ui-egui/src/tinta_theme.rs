//! Tinta Office: the Tinta look, the colours and control shapes of Tinta Correo carried over to
//! Tinta PDF. The title bar has a wash of the app's colour; the window sits on a soft warm grey;
//! panels, menus, dialogs and fields are white cards; corners are rounder. The accent is the red of
//! the Tinta PDF icon.
//!
//! Since the craft framework UI, the look is a craft design theme (`tinta/tinta-pdf.json`) that
//! [`PdfCraftApp::root_env`](crate::PdfCraftApp) hands the framework instead of upstream's Graphite
//! while the look is on. Only the chrome changes, never the layout or the pages. Off (Preferences ›
//! Appearance › Tinta Office look, `view.tinta_look`), the interface is upstream's. The switch is
//! kept in the settings (`view.tinta_look`) and is on unless turned off.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use craft::theme::ThemeDef;

/// On until the settings say otherwise.
static ON: AtomicBool = AtomicBool::new(true);

/// Whether the Tinta look shows. Never in this crate's unit tests: they share one process, and
/// upstream's compare colours with the framework's palette whatever other tests switch on.
pub fn on() -> bool {
    !cfg!(test) && allowed() && chosen()
}

/// The saved choice, whether or not this program shows the look ([`allow`]).
pub fn chosen() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Set by the desktop app ([`allow`]): only it shows the Tinta look. Upstream's integration tests
/// and examples compare colours with the framework's palette, so they keep it, unless `TINTA_LOOK`
/// is set in the environment (for screenshots of the Tinta look).
static ALLOWED: AtomicBool = AtomicBool::new(false);

/// Let this program show the Tinta look (the desktop app calls it once, at start).
pub fn allow() {
    ALLOWED.store(true, Ordering::Relaxed);
}

fn allowed() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    ALLOWED.load(Ordering::Relaxed) || *ENV.get_or_init(|| std::env::var_os("TINTA_LOOK").is_some())
}

/// Turn the Tinta look on or off; true when that changed it. The next frame's root environment
/// carries it.
pub fn set(on: bool) -> bool {
    ON.swap(on, Ordering::Relaxed) != on
}

/// The theme file.
const SOURCE: &str = include_str!("tinta/tinta-pdf.json");

/// The Tinta theme, parsed once; `None` (with a log line) if the file were unreadable, which the
/// tests rule out, so the app falls back to upstream's theme instead of failing.
pub fn theme() -> Option<Arc<ThemeDef>> {
    static THEME: std::sync::OnceLock<Option<Arc<ThemeDef>>> = std::sync::OnceLock::new();
    THEME
        .get_or_init(|| match craft::theme::format::parse(SOURCE.as_bytes()) {
            Ok(file) => Some(Arc::new(file.theme)),
            Err(errors) => {
                log::warn!("the Tinta theme is unreadable, using the standard one: {errors:?}");
                None
            }
        })
        .clone()
}

/// PdfCraft's sizes with the Tinta look's air: controls a little taller and more room between rows
/// and in dialogs, as in Tinta Correo. Gaps along a row stay as they are: wider ones make the
/// toolbars fold their groups earlier.
pub(crate) fn app_sizes(base: &Arc<craft::theme::AppSizes>) -> Arc<craft::theme::AppSizes> {
    static SIZES: std::sync::OnceLock<Arc<craft::theme::AppSizes>> = std::sync::OnceLock::new();
    SIZES
        .get_or_init(|| {
            let mut sizes = (**base).clone();
            for (path, value) in
                [("size.control.md", 32.0), ("space.gap.row", 7.0), ("space.gap.stack", 9.0), ("space.gap.section", 18.0), ("space.pad.dialog", 16.0)]
            {
                sizes.comfortable.insert(path.into(), craft::theme::SizeValue::Number(value));
            }
            Arc::new(sizes)
        })
        .clone()
}

/// The theme the window uses this frame: the Tinta one while the look is on.
pub(crate) fn current() -> Option<Arc<ThemeDef>> {
    if on() { theme() } else { None }
}

/// The checkbox in Preferences › Appearance.
pub(crate) const LABEL: &str = "Tinta Office look";

#[cfg(test)]
mod tests {
    use super::*;

    /// The embedded file parses and validates as a craft design theme with both variants.
    #[test]
    fn the_tinta_theme_parses() {
        let theme = theme().expect("tinta-pdf.json parses");
        assert_eq!(theme.id.as_str(), "tinta.pdf");
    }

    /// The label is translated into every language the fork's strings cover.
    #[test]
    fn the_label_is_translated() {
        let rows = include_str!("i18n/tinta.tsv");
        let langs: std::collections::BTreeSet<&str> = rows.lines().filter_map(|l| l.split('\t').next()).collect();
        for lang in langs {
            assert!(rows.lines().any(|l| l.starts_with(&format!("{lang}\t{LABEL}\t"))), "{lang} has no {LABEL:?}");
        }
    }
}
