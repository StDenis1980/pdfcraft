//! Picture ▸ Rotate by angle…: turns a picture on the page by any number of degrees, as the knob does.

use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::Text;
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::patterns::form_dialogs::FormDialog;
use craft::ui::sections::{DialogRole, FooterButton};
use craft::ui::text::TextField;
use egui::Ui;
use pdfcraft_engine::{Edit, ImageEdit};

use crate::PdfCraftApp;

/// The most degrees one turn takes: a turn past a full circle is the same picture.
const MAX_DEGREES: f64 = 360.0;

pub(crate) struct ImageAngleDialog {
    id: DialogId,
    page: usize,
    index: usize,
    text: String,
    apply: bool,
}

/// The angle `text` reads as, clockwise degrees, if it is one.
fn parse_angle(text: &str) -> Option<f64> {
    let value: f64 = text.trim().trim_end_matches('°').trim().replace(',', ".").parse().ok()?;
    (value.is_finite() && value.abs() <= MAX_DEGREES && value != 0.0).then_some(value)
}

impl StackDialog for ImageAngleDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        self.id
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<()>> {
        let ImageAngleDialog { text, apply, .. } = self;
        let valid = parse_angle(text).is_some();
        let close = FooterButton::new(tl!("Close").to_string(), DialogRole::Cancel);
        let form = FormDialog::new(tl!("Rotate picture by angle").to_string(), Bind::bound(text)).shaped(|d| d.buttons([close]));
        let out = form.show(ui, |ui, _, t| {
            Field::new(tl!("Angle in degrees, clockwise")).show(ui, |ui, _| {
                Row::new().show(ui, |ui, _| {
                    let edit = TextField::new(tl!("Angle in degrees, clockwise"), Bind::bound(t)).submits().show(ui);
                    let go = Button::new(tl!("Rotate")).enabled(valid).show(ui).clicked();
                    if valid && (go || edit.submitted) {
                        *apply = true;
                    }
                });
            });
            if !valid && !t.trim().is_empty() {
                Text::new(tl!("Type a number from -360 to 360, not 0.").to_string()).show(ui);
            }
            true
        });
        out.closed.map(|_| DialogResult::Cancel)
    }
}

impl PdfCraftApp {
    /// Opens the angle dialog for picture `index` on `page` of the active document.
    pub(crate) fn open_image_angle(&mut self, page: usize, index: usize) {
        crate::dialogs::host::open(self, ImageAngleDialog { id: dialog_id("image-angle"), page, index, text: "15".into(), apply: false });
    }

    /// Turns the picture when the open dialog's Rotate was pressed, and closes it.
    pub(crate) fn image_angle_pass(&mut self, _ctx: &egui::Context) {
        let Some(dialog) = self.dialogs.get_mut::<ImageAngleDialog>() else { return };
        if !std::mem::take(&mut dialog.apply) {
            return;
        }
        let (page, index, degrees) = (dialog.page, dialog.index, parse_angle(&dialog.text));
        let (Some(degrees), Some(view)) = (degrees, self.active.and_then(|i| self.views.get_mut(i))) else { return };
        view.session.pending_edit = Some(Edit::EditPageImage { page, index, change: ImageEdit::RotateBy(degrees) });
        let id = dialog.id;
        self.dialogs.close_by_id(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotate_turns_the_picture_the_dialog_was_opened_for_by_the_typed_angle() -> Result<(), Box<dyn std::error::Error>> {
        let ctx = egui::Context::default();
        let mut app = PdfCraftApp::for_unit_tests();
        let bytes = app.session.create_blank(300.0, 500.0, 1)?;
        app.open_bytes(&ctx, "a.pdf", None, (*bytes).clone())?;
        app.open_image_angle(0, 2);
        let dialog = app.dialogs.get_mut::<ImageAngleDialog>().ok_or("the dialog is open")?;
        dialog.text = "-30".into();
        dialog.apply = true;
        app.image_angle_pass(&ctx);
        let edit = app.views[0].session.pending_edit.take();
        assert!(
            matches!(edit, Some(Edit::EditPageImage { page: 0, index: 2, change: ImageEdit::RotateBy(d) }) if (d + 30.0).abs() < 1e-9),
            "{edit:?}"
        );
        Ok(())
    }

    #[test]
    fn angles_read_with_a_comma_or_a_degree_sign_and_zero_or_huge_ones_are_refused() {
        assert_eq!(parse_angle("12,5°"), Some(12.5));
        assert_eq!(parse_angle(" -30 "), Some(-30.0));
        assert!(parse_angle("0").is_none() && parse_angle("720").is_none() && parse_angle("abc").is_none() && parse_angle("NaN").is_none());
    }
}
