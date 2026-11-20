//! Couch mode (local build): a larger UI zoom for reading the app from the sofa, a few metres
//! from the TV. View › Couch Mode, or a long press of F6 (`UiState::long_press_keys`), toggles it.
//! It lives in memory only: the saved UI Scaling preference is never written, so turning the mode
//! off puts that exact value back, and a restart starts in the normal scale. The selection handles
//! and the rest of the chrome are drawn in points and grow with the zoom; the canvas cursor follows
//! General › Scale Cursor Proportional to UI as it does at any other zoom.

use egui::{Align2, Area, Color32, Frame, Id, Order, RichText, vec2};

use super::VectorcraftApp;

/// The UI zoom of couch mode, above the 2.0 ceiling of the UI Scaling preference.
pub(crate) const ZOOM: f32 = 3.0;

/// How long the toast stays up.
const TOAST_SECONDS: f64 = 1.8;

/// Flips couch mode and queues its toast → whether it is now on.
pub(crate) fn toggle(app: &mut VectorcraftApp) -> bool {
    app.couch_mode = !app.couch_mode;
    let text = if app.couch_mode { "Couch mode on" } else { "Couch mode off" };
    app.status(text);
    // The clock starts at the first frame that draws it.
    app.couch_toast = Some((text.to_owned(), None));
    app.couch_mode
}

/// Draws the toast of the last toggle at the bottom centre until it runs out.
pub(crate) fn show_toast(app: &mut VectorcraftApp, ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    let Some((text, until)) = app.couch_toast.as_mut() else { return };
    let until = *until.get_or_insert(now + TOAST_SECONDS);
    if now >= until {
        app.couch_toast = None;
        return;
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
    let text = crate::i18n::msg(text);
    Area::new(Id::unique("couch-mode-toast")).order(Order::Tooltip).interactable(false).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -48.0)).show(
        ctx,
        |ui| {
            Frame::popup(ui.style()).fill(Color32::from_black_alpha(224)).corner_radius(12.0).inner_margin(vec2(24.0, 12.0)).show(ui, |ui| {
                ui.label(RichText::new(text).size(22.0).color(Color32::WHITE));
            });
        },
    );
}

#[cfg(test)]
mod tests;
