//! Tinta Office: the "What's new in Preview 5" window. The desktop app turns it on with its
//! settings folder ([`enable`]); it then opens by itself once, the first time this release starts
//! (a small file in that folder remembers it, [`SEEN_FILE`]), and again whenever the What's new
//! command asks ([`request`]). Close, Esc or a click outside closes it. Without [`enable`]
//! (upstream's builds, tests, the web, the command line) it never opens, and the command says so.
//!
//! The same file lives in all five Tinta apps, each with its own list, written from that app's
//! release notes (`docs/tinta-releases/`). Its strings are translated here, not in the
//! shared catalogues, so syncing with upstream never conflicts: the list in Spanish and Ukrainian,
//! as the notes are (Catalan, Galician and Basque read the Spanish list), the title and buttons in
//! every interface language Tinta ships; anything else reads English.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use craft::ui::contract::{Bind, ShowContainer as _};
use craft::ui::dialog::BlockingOverlay;
use egui::{Align, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, RichText, Sense, Stroke, pos2, vec2};

/// The release this list describes. A later release's list opens by itself once again.
pub const RELEASE: &str = "preview-5";
/// In the settings folder: the release whose list already opened by itself.
pub const SEEN_FILE: &str = "tinta-whats-new.txt";
/// The app the list is about.
const APP: &str = "Tinta PDF";
const MAX_WIDTH: f32 = 520.0;
/// The list scrolls past this share of the window's height.
const MAX_HEIGHT_SHARE: f32 = 0.6;
/// Room the header, the list's margins and the Close row take, and some air round the window.
const CHROME_HEIGHT: f32 = 340.0;
/// The app's colour (its icon's), light and dark: the badge, the numbers and Close.
const ACCENT: [Color32; 2] = [Color32::from_rgb(0xA8, 0x35, 0x2A), Color32::from_rgb(0xE5, 0x7A, 0x6C)];

/// Set by [`enable`]: the settings folder, or `None` when this run keeps no settings (the window
/// still opens on request, but never by itself).
static ENABLED: OnceLock<Option<PathBuf>> = OnceLock::new();
/// Asked for (by the command, or due at start) without a `Context` at hand: opens on the next frame.
static REQUESTED: AtomicBool = AtomicBool::new(false);

/// The desktop app: turn the window on. It opens on the first frame when this release's list has
/// not opened by itself before in `settings`.
pub fn enable(settings: Option<PathBuf>) {
    let due = settings.as_deref().is_some_and(|dir| !seen(dir));
    if ENABLED.set(settings).is_ok() && due {
        REQUESTED.store(true, Ordering::Relaxed);
    }
}

/// Whether this build shows the window (the desktop app turned it on).
pub fn available() -> bool {
    ENABLED.get().is_some()
}

/// The What's new command: open the window on the next frame. `false` when this build has no
/// such window (nothing opens).
pub fn request() -> bool {
    let on = available();
    if on {
        REQUESTED.store(true, Ordering::Relaxed);
    }
    on
}

/// Whether this release's list already opened by itself with these settings.
pub fn seen(settings: &Path) -> bool {
    std::fs::read_to_string(settings.join(SEEN_FILE)).is_ok_and(|s| s.trim() == RELEASE)
}

/// Remember that this release's list opened; `false` when the file could not be written (the
/// list then opens again next start).
pub fn remember(settings: &Path) -> bool {
    std::fs::create_dir_all(settings).and_then(|()| std::fs::write(settings.join(SEEN_FILE), RELEASE)).is_ok()
}

/// Each frame, after the window's own dialogs: opens what was asked for and draws the window.
pub fn show(ui: &mut egui::Ui, lang: &str) {
    let ctx = ui.ctx().clone();
    if REQUESTED.swap(false, Ordering::Relaxed) {
        open(&ctx);
        if let Some(Some(dir)) = ENABLED.get() {
            let _ = remember(dir);
        }
    }
    draw(ui, lang);
}

fn id() -> Id {
    Id::unique("tinta.whatsNew")
}

/// Open the window in `ctx` (its Close button takes the keyboard focus).
pub fn open(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(id(), true));
}

pub fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(id())).is_some()
}

/// Draw the window when it is open, in the same design in all five Tinta apps: a header washed
/// with the app's colour (its badge, its name, the title and what kind of version this is), the
/// changes as a numbered list that scrolls when long, and Close in the app's colour. The colours
/// are Tinta Office's own, light or dark as the window is, so the window looks the same whichever
/// look the app has.
pub fn draw(ui: &mut egui::Ui, lang: &str) {
    let dark = usize::from(ui.ctx().global_style().visuals.dark_mode);
    draw_with(ui, lang, ACCENT[dark]);
}

fn draw_with(ui: &mut egui::Ui, lang: &str, accent: Color32) {
    let ctx = ui.ctx().clone();
    // `true` until Close has taken the focus once.
    let Some(focus) = ctx.data(|d| d.get_temp::<bool>(id())) else {
        return;
    };
    let style = ctx.global_style();
    let c = Look::new(style.visuals.dark_mode, accent);
    let list = list(lang);
    let screen = ctx.content_rect();
    let width = MAX_WIDTH.min(screen.width() - 48.0).max(260.0);
    // The list scrolls; the header and the Close row around it need room too, so a low window shrinks the list.
    let max_height = (screen.height() * MAX_HEIGHT_SHARE).min(screen.height() - CHROME_HEIGHT).max(60.0);
    let frame = Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1.0, c.border))
        .corner_radius(CornerRadius::same(RADIUS))
        .shadow(style.visuals.window_shadow)
        .inner_margin(Margin::ZERO);
    // A framework modal layer without a card: the window's own frame is the card. The window below takes
    // no keys or shortcuts while it is up, Esc closes it, and Tab stays inside it.
    let mut close = false;
    let mut open = true;
    let shown = BlockingOverlay::new(tr(lang, TITLE).to_string())
        .scrim(true)
        .cursor(craft::behavior::CursorIcon::Default)
        .cancellable(true)
        .opened(Bind::bound(&mut open))
        .show(ui, |ui, _| {
            // The Close button holds the focus, and a focused widget keeps Escape from the layer's own rule.
            close |= ui.input(|i| i.key_pressed(egui::Key::Escape));
            close |= frame
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    let mut close = false;
                    let top = CornerRadius { nw: RADIUS, ne: RADIUS, sw: 0, se: 0 };
                    Frame::new().fill(c.header).corner_radius(top).inner_margin(Margin { left: 24, right: 14, top: 14, bottom: 20 }).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            badge(ui, &c);
                            ui.add_space(10.0);
                            ui.label(RichText::new(APP).size(13.5).color(c.accent_text));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| close |= close_cross(ui, &c, tr(lang, CLOSE)));
                        });
                        ui.add_space(12.0);
                        ui.add(egui::Label::new(RichText::new(tr(lang, TITLE)).size(23.0).color(c.text)).wrap());
                        ui.add_space(10.0);
                        Frame::new().fill(c.pill).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(list.intro).size(12.5).color(c.accent_text)).wrap());
                        });
                    });
                    Frame::new().inner_margin(Margin { left: 24, right: 10, top: 20, bottom: 4 }).show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(max_height).auto_shrink([false, true]).show(ui, |ui| {
                            Frame::new().inner_margin(Margin { left: 0, right: 14, top: 0, bottom: 0 }).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for (n, (title, text)) in list.items.iter().enumerate() {
                                    item(ui, &c, n + 1, title, text);
                                    ui.add_space(16.0);
                                }
                            });
                        });
                    });
                    let line = ui.cursor().top();
                    ui.painter().hline(ui.max_rect().x_range(), line, Stroke::new(1.0, c.border));
                    Frame::new().inner_margin(Margin { left: 24, right: 24, top: 14, bottom: 16 }).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        // In a row: a right-to-left layout alone fills all the height there is, and `Align::Center`
                        // then puts the button in the middle of a layer as tall as the screen's scroll, far below it.
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let button = primary(ui, &c, tr(lang, CLOSE));
                                if focus {
                                    button.request_focus();
                                }
                                close |= button.clicked();
                            });
                        });
                    });
                    close
                })
                .inner;
        });
    if close || !open || shown.output.closed.is_some() {
        ctx.data_mut(|d| d.remove::<bool>(id()));
    } else if focus {
        ctx.data_mut(|d| d.insert_temp(id(), false));
    }
}

/// The window's corners.
const RADIUS: u8 = 14;

/// The window's colours: Tinta Office's neutrals, light or dark, with the app's colour.
struct Look {
    card: Color32,
    header: Color32,
    pill: Color32,
    text: Color32,
    weak: Color32,
    border: Color32,
    accent: Color32,
    accent_text: Color32,
    accent_soft: Color32,
    on_accent: Color32,
}

impl Look {
    fn new(dark: bool, accent: Color32) -> Self {
        let (card, text, weak, border) = if dark {
            (
                Color32::from_rgb(0x2A, 0x26, 0x27),
                Color32::from_rgb(0xEC, 0xE8, 0xDF),
                Color32::from_rgb(0xB8, 0xB3, 0xB0),
                Color32::from_rgb(0x45, 0x3E, 0x3E),
            )
        } else {
            (Color32::WHITE, Color32::from_rgb(0x1F, 0x24, 0x30), Color32::from_rgb(0x5C, 0x5E, 0x66), Color32::from_rgb(0xE6, 0xE1, 0xE0))
        };
        Look {
            card,
            header: mix(card, accent, if dark { 0.14 } else { 0.08 }),
            pill: mix(card, accent, if dark { 0.26 } else { 0.15 }),
            text,
            weak,
            border,
            accent,
            accent_text: if dark { mix(accent, Color32::WHITE, 0.25) } else { mix(accent, Color32::BLACK, 0.12) },
            accent_soft: mix(card, accent, if dark { 0.28 } else { 0.14 }),
            on_accent: if dark { Color32::from_rgb(0x14, 0x12, 0x12) } else { Color32::WHITE },
        }
    }
}

/// `a` moved `share` (0 to 1) of the way to `b`.
fn mix(a: Color32, b: Color32, share: f32) -> Color32 {
    let s = share.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * s).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

/// The app's badge: a rounded square in its colour with a four-pointed star, "new".
fn badge(ui: &mut egui::Ui, c: &Look) {
    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, c.accent);
    let m = rect.center();
    let (far, near) = (8.5, 2.4);
    let points = [
        pos2(m.x, m.y - far),
        pos2(m.x + near, m.y - near),
        pos2(m.x + far, m.y),
        pos2(m.x + near, m.y + near),
        pos2(m.x, m.y + far),
        pos2(m.x - near, m.y + near),
        pos2(m.x - far, m.y),
        pos2(m.x - near, m.y - near),
    ];
    // A fan from the middle: the star is not convex, but every point sees the middle.
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(m, c.on_accent);
    for p in points {
        mesh.colored_vertex(p, c.on_accent);
    }
    for i in 0..8u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 8);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The cross in the header's corner; `true` when clicked.
fn close_cross(ui: &mut egui::Ui, c: &Look, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    if resp.hovered() {
        ui.painter().rect_filled(rect, 8.0, c.pill);
    }
    let color = if resp.hovered() { c.accent_text } else { c.weak };
    let r = rect.shrink(10.0);
    let stroke = Stroke::new(1.6, color);
    ui.painter().line_segment([r.left_top(), r.right_bottom()], stroke);
    ui.painter().line_segment([r.right_top(), r.left_bottom()], stroke);
    resp.on_hover_text(tip).clicked()
}

/// One change: its number in a soft circle of the app's colour, its title and its sentence.
fn item(ui: &mut egui::Ui, c: &Look, n: usize, title: &str, text: &str) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 13.0, c.accent_soft);
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, n.to_string(), FontId::proportional(12.5), c.accent_text);
        ui.add_space(14.0);
        ui.vertical(|ui| {
            ui.add_space(3.0);
            ui.add(egui::Label::new(RichText::new(title).size(15.0).color(c.text)).wrap());
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(text).size(13.5).color(c.weak)).wrap());
        });
    });
}

/// Close: the app's colour, a little darker (lighter in the dark) under the pointer.
fn primary(ui: &mut egui::Ui, c: &Look, label: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(14.0), c.on_accent);
    let (rect, resp) = ui.allocate_exact_size(vec2((galley.size().x + 40.0).max(104.0), 36.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let toward = if c.on_accent == Color32::WHITE { Color32::BLACK } else { Color32::WHITE };
    let fill = if resp.is_pointer_button_down_on() {
        mix(c.accent, toward, 0.2)
    } else if resp.hovered() {
        mix(c.accent, toward, 0.1)
    } else {
        c.accent
    };
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.5), 10.0, Stroke::new(2.0, c.accent_soft), egui::StrokeKind::Outside);
    }
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, c.on_accent);
    resp
}

/// What's new: one release's highlights in one language.
struct List {
    /// What kind of version this is.
    intro: &'static str,
    /// Each change: a short title and a sentence or two.
    items: &'static [(&'static str, &'static str)],
}

/// The list in `lang`: Spanish also for Catalan, Galician and Basque, English when there is none.
fn list(lang: &str) -> &'static List {
    match base(lang).as_str() {
        "es" | "ca" | "gl" | "eu" => &ES,
        "uk" => &UK,
        _ => &EN,
    }
}

/// `es` for `es-ES`, `ca` for `ca-valencia`, `pt` for `pt_BR`.
fn base(lang: &str) -> String {
    lang.split(['-', '_']).next().unwrap_or(lang).to_ascii_lowercase()
}

/// English: the source.
const EN: List = List {
    intro: "A test version: work on copies of your documents.",
    items: &[
        (
            "New interface",
            "Tinta PDF moves to the original project's new interface: tabs like a web browser's, which you can group and pin, and a command palette that finds any command.",
        ),
        ("Selected text", "The actions for selected text are compact icon buttons that open at the end of the selection."),
        ("Deleting pages", "Tinta PDF asks before it deletes pages."),
        ("Printing", "Printer's marks and bleed can be printed on the sheets."),
        (
            "Bookmarks and accessibility",
            "Tinta PDF can suggest an outline of bookmarks for you to review, and automatic tagging marks running headers, footers and page numbers so screen readers skip them.",
        ),
        ("Forms", "Dynamic XFA forms lay out and run their scripts more faithfully."),
        ("Linux", "Pinch to zoom works on Wayland touchpads."),
    ],
};

/// Spanish (also read in Catalan, Galician and Basque).
const ES: List = List {
    intro: "Versión de prueba: úsela con copias de sus documentos.",
    items: &[
        (
            "Nueva interfaz",
            "Tinta PDF pasa a la nueva interfaz del proyecto original: pestañas como las de un navegador, que se pueden agrupar y fijar, y una paleta de comandos que encuentra cualquier comando.",
        ),
        ("Texto seleccionado", "Las acciones para el texto seleccionado son botones con iconos compactos que se abren al final de la selección."),
        ("Eliminar páginas", "Tinta PDF pregunta antes de eliminar páginas."),
        ("Imprimir", "Se pueden imprimir marcas de impresión y sangrado en las hojas."),
        (
            "Marcadores y accesibilidad",
            "Tinta PDF puede proponer un esquema de marcadores para que lo revise, y el etiquetado automático marca encabezados, pies y números de página para que los lectores de pantalla los omitan.",
        ),
        ("Formularios", "Los formularios XFA dinámicos se maquetan y ejecutan sus guiones con más fidelidad."),
        ("Linux", "El gesto de pellizcar para hacer zoom funciona en los paneles táctiles con Wayland."),
    ],
};

/// Ukrainian.
const UK: List = List {
    intro: "Тестова версія: працюйте з копіями документів.",
    items: &[
        (
            "Новий інтерфейс",
            "Tinta PDF переходить на новий інтерфейс оригінального проєкту: вкладки як у браузері, які можна групувати й закріплювати, і палітра команд, що знаходить будь-яку команду.",
        ),
        ("Виділений текст", "Дії з виділеним текстом тепер компактні кнопки-значки, що з'являються в кінці виділення."),
        ("Видалення сторінок", "Tinta PDF питає, перш ніж видалити сторінки."),
        ("Друк", "На аркушах можна друкувати мітки друкарні й виліт."),
        (
            "Закладки й доступність",
            "Tinta PDF може запропонувати структуру закладок, яку ви переглянете, а автоматичне тегування позначає колонтитули й номери сторінок, щоб програми читання з екрана їх пропускали.",
        ),
        ("Форми", "Динамічні форми XFA точніше розкладаються й виконують свої скрипти."),
        ("Linux", "Масштабування щипком працює на тачпадах у Wayland."),
    ],
};

pub const TITLE: &str = "What's new in Preview 5";
pub const CLOSE: &str = "Close";
/// The command's name in menus and on buttons.
pub const MENU: &str = "What's new";

/// The strings above, in the order of each row of [`TRANSLATIONS`].
const STRINGS: [&str; 3] = [TITLE, CLOSE, MENU];

/// `text` (one of the constants above) in the language `lang` (`es`, `ca-valencia`, `pt_BR`…),
/// English when that language has no translation.
pub fn tr(lang: &str, text: &'static str) -> &'static str {
    let full = lang.replace('_', "-").to_ascii_lowercase();
    let lang = base(lang);
    let Some(i) = STRINGS.iter().position(|s| *s == text) else {
        return text;
    };
    TRANSLATIONS
        .iter()
        .find(|(code, _)| *code == full)
        .or_else(|| TRANSLATIONS.iter().find(|(code, _)| *code == lang))
        .and_then(|(_, t)| t.get(i).copied())
        .unwrap_or(text)
}

/// Each language's translations, in the order of [`STRINGS`].
const TRANSLATIONS: &[(&str, [&str; 3])] = &[
    ("es", ["Novedades de la vista previa 5", "Cerrar", "Novedades"]),
    ("ca", ["Novetats de la vista prèvia 5", "Tanca", "Novetats"]),
    ("gl", ["Novidades da vista previa 5", "Pechar", "Novidades"]),
    ("eu", ["5. aurrebistako berrikuntzak", "Itxi", "Berrikuntzak"]),
    ("uk", ["Що нового в попередній версії 5", "Закрити", "Що нового"]),
    ("it", ["Novità dell'anteprima 5", "Chiudi", "Novità"]),
    ("fr", ["Nouveautés de la préversion 5", "Fermer", "Nouveautés"]),
    ("de", ["Neu in Vorschau 5", "Schließen", "Neuigkeiten"]),
    ("pl", ["Co nowego w wersji zapoznawczej 5", "Zamknij", "Co nowego"]),
    ("ro", ["Noutăți în versiunea de previzualizare 5", "Închide", "Noutăți"]),
    ("cs", ["Novinky v náhledové verzi 5", "Zavřít", "Novinky"]),
    ("lt", ["Kas naujo 5-ojoje peržiūros versijoje", "Uždaryti", "Kas naujo"]),
    ("pt-pt", ["Novidades da versão de antevisão 5", "Fechar", "Novidades"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, lang: &str) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 768.0))),
            events,
            ..Default::default()
        };
        // The window is a framework layer: the runtime is installed on the context, as the app's window does.
        if ctx.cumulative_pass_nr() == 0 {
            crate::PdfCraftApp::install_runtime(ctx);
        }
        let mut out = ctx.run_ui(input, |ui| draw(ui, lang));
        out.textures_delta.clear();
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tinta-whats-new-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_list_opens_by_itself_once_per_release() {
        let dir = temp_dir("seen");
        assert!(!seen(&dir));
        assert!(remember(&dir));
        assert!(seen(&dir));
        // An older release's mark: the new list is due again.
        assert!(std::fs::write(dir.join(SEEN_FILE), "preview-4").is_ok());
        assert!(!seen(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn escape_closes_the_window() {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1024.0, 768.0)).build_ui_state(|ui, _: &mut ()| draw(ui, "en"), ());
        crate::PdfCraftApp::install_runtime(&h.ctx);
        h.run_steps(2);
        assert!(!is_open(&h.ctx));
        open(&h.ctx);
        h.run_steps(3);
        assert!(is_open(&h.ctx));
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: Some(egui::Key::Escape),
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        h.run_steps(3);
        assert!(!is_open(&h.ctx));
    }

    #[test]
    fn the_window_draws_in_every_language() {
        for lang in ["en", "es", "ca-valencia", "gl", "eu", "uk", "it", "fr", "de", "pl", "ro", "cs", "lt", "pt-PT", "pt_BR", "ja"] {
            let ctx = egui::Context::default();
            open(&ctx);
            frame(&ctx, vec![], lang);
            frame(&ctx, vec![], lang);
            assert!(is_open(&ctx), "{lang}");
        }
    }

    #[test]
    fn every_list_has_every_item() {
        for list in [&ES, &UK] {
            assert_eq!(list.items.len(), EN.items.len());
            assert!(!list.intro.is_empty());
            assert!(list.items.iter().all(|(title, text)| !title.is_empty() && !text.is_empty()));
        }
        assert!(!std::ptr::eq(list("ca-valencia"), list("en")));
        assert!(std::ptr::eq(list("ca-valencia"), list("es")));
        assert!(std::ptr::eq(list("pt-BR"), list("en")));
    }

    #[test]
    fn every_string_is_translated() {
        for (lang, t) in TRANSLATIONS {
            for (en, tr) in STRINGS.iter().zip(t) {
                assert!(!tr.is_empty(), "{lang}: {en}");
            }
        }
        assert_ne!(tr("uk", CLOSE), CLOSE);
        assert_eq!(tr("pt-BR", CLOSE), CLOSE);
    }

    /// The Close button sits inside the window, on screen, below the list.
    #[test]
    fn the_close_button_is_on_screen() {
        use egui_kittest::kittest::Queryable;
        for size in [egui::vec2(1024.0, 768.0), egui::vec2(1600.0, 1000.0), egui::vec2(800.0, 500.0)] {
            let mut h = egui_kittest::Harness::builder().with_size(size).build_ui_state(|ui, _: &mut ()| draw(ui, "en"), ());
            crate::PdfCraftApp::install_runtime(&h.ctx);
            h.run_steps(2);
            open(&h.ctx);
            h.run_steps(4);
            let close: Vec<_> = h.query_all_by_label("Close").collect();
            assert!(!close.is_empty(), "a Close control exists at {size:?}");
            let button = close.iter().map(|n| n.rect()).max_by(|a, b| a.min.y.total_cmp(&b.min.y)).unwrap_or(egui::Rect::NOTHING);
            assert!(button.max.y <= size.y && button.min.y >= 0.0, "Close is inside the screen at {size:?}: {button:?}");
        }
    }

    /// The window is a modal layer: keys do not reach the document under it.
    #[test]
    fn keys_under_the_window_do_not_turn_the_page() {
        use crate::tinta_reports::tests::{page_turning_harness, press_next_page};
        let mut h = page_turning_harness();
        let moved = press_next_page(&mut h);
        assert!(moved > 0, "the key turns the page when nothing is open");
        open(&h.ctx);
        h.run_steps(3);
        assert!(is_open(&h.ctx));
        assert_eq!(press_next_page(&mut h), moved, "a key turned the page under the window");
    }
}
