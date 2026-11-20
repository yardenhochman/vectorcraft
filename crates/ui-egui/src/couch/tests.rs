use serde_json::json;

use super::*;

fn app() -> VectorcraftApp {
    VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default())
}

/// One frame of the whole app, as the hosts run it. egui applies a zoom change the pass after it
/// was set, so a test that reads the zoom runs [`settle`].
fn frame(ctx: &egui::Context, app: &mut VectorcraftApp, time: f64) {
    let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0)));
    crate::testing::part_frame(app, ctx, egui::RawInput { screen_rect, time: Some(time), ..Default::default() }, |app, ui| {
        app.tick(ui.ctx());
        show_toast(app, ui.ctx());
    });
}

fn settle(ctx: &egui::Context, app: &mut VectorcraftApp, time: f64) {
    for i in 0..3 {
        frame(ctx, app, time + f64::from(i) * 0.01);
    }
}

/// Couch mode zooms past the preference's ceiling, and leaving it restores the saved scale
/// exactly, with the saved preference untouched throughout.
#[test]
fn couch_mode_zooms_and_restores_the_saved_scale_without_touching_it() {
    let mut app = app();
    app.run("prefs.set", json!({"key": "uiScaling", "value": 1.25})).unwrap();
    let before = serde_json::to_value(&app.session.prefs).unwrap();
    let ctx = crate::testing::ui_context();
    settle(&ctx, &mut app, 0.0);
    assert_eq!(ctx.zoom_factor(), 1.25);

    crate::menus::invoke(&mut app, "view.couchMode", json!({}));
    settle(&ctx, &mut app, 1.0);
    assert!(app.couch_mode);
    assert_eq!(ctx.zoom_factor(), ZOOM);
    assert!(ZOOM > 2.0, "couch mode goes beyond the preference's ceiling");
    assert_eq!(serde_json::to_value(&app.session.prefs).unwrap(), before, "the saved preferences are untouched while on");

    crate::menus::invoke(&mut app, "view.couchMode", json!({}));
    settle(&ctx, &mut app, 2.0);
    assert!(!app.couch_mode);
    assert_eq!(ctx.zoom_factor(), 1.25, "the exact previous scale is back");
    assert_eq!(serde_json::to_value(&app.session.prefs).unwrap(), before);
}

/// Changing UI Scaling in Preferences while couch mode is on changes what the mode returns to,
/// not the couch zoom.
#[test]
fn a_scaling_change_during_couch_mode_applies_after_it() {
    let mut app = app();
    let ctx = crate::testing::ui_context();
    assert!(toggle(&mut app));
    app.run("prefs.set", json!({"key": "uiScaling", "value": 1.5})).unwrap();
    settle(&ctx, &mut app, 0.0);
    assert_eq!(ctx.zoom_factor(), ZOOM);
    assert!(!toggle(&mut app));
    settle(&ctx, &mut app, 1.0);
    assert_eq!(ctx.zoom_factor(), 1.5);
}

/// The View menu has the item, and it is checked while couch mode is on.
#[test]
fn the_menu_item_is_checked_while_couch_mode_is_on() {
    let mut app = app();
    let item = |app: &VectorcraftApp| crate::menus::menu_entries(app).into_iter().find(|e| e.command.as_deref() == Some("view.couchMode"));
    assert_eq!(item(&app).map(|e| e.path), Some(vec!["View".to_owned()]), "View has Couch Mode");
    assert_eq!(crate::menus::checked(&app, "view.couchMode", &json!({})), Some(false));
    app.run("view.couchMode", json!({})).unwrap();
    assert_eq!(crate::menus::checked(&app, "view.couchMode", &json!({})), Some(true));
}

/// The toast names the new state, is gone after its time and does not outlive a second toggle's text.
#[test]
fn the_toast_names_the_state_and_expires() {
    let mut app = app();
    let ctx = crate::testing::ui_context();
    toggle(&mut app);
    assert_eq!(app.couch_toast.as_ref().map(|t| t.0.as_str()), Some("Couch mode on"));
    frame(&ctx, &mut app, 10.0);
    assert!(app.couch_toast.is_some(), "still up on its first frame");
    frame(&ctx, &mut app, 10.0 + TOAST_SECONDS / 2.0);
    assert!(app.couch_toast.is_some());
    frame(&ctx, &mut app, 10.0 + TOAST_SECONDS + 0.1);
    assert!(app.couch_toast.is_none());
    toggle(&mut app);
    assert_eq!(app.couch_toast.as_ref().map(|t| t.0.as_str()), Some("Couch mode off"));
}
