use serde_json::json;

use super::*;

/// A folder of its own under the system temporary folder, removed afterwards.
struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!("vc-long-press-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One frame of the whole app, as the hosts run it (the raw input hook included).
fn frame(ctx: &egui::Context, app: &mut VectorcraftApp, time: f64, events: Vec<Event>) {
    let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0)));
    crate::testing::app_frame(app, ctx, egui::RawInput { events, screen_rect, time: Some(time), focused: true, ..Default::default() });
}

fn f5(pressed: bool, repeat: bool) -> Event {
    Event::Key { key: Key::F5, physical_key: Some(Key::F5), pressed, repeat, modifiers: Modifiers::NONE }
}

/// The interface state F5's own shortcut changes (the Brushes panel), without the status line.
fn panels(app: &VectorcraftApp) -> serde_json::Value {
    let mut v = serde_json::to_value(&app.ui).unwrap();
    v.as_object_mut().unwrap().remove("status");
    v
}

fn app_with(marker: &std::path::Path) -> VectorcraftApp {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    app.ui.long_press_keys.insert("F5".into(), format!("touch '{}'", marker.display()));
    app
}

fn wait_for(path: &std::path::Path) -> bool {
    (0..40).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        path.exists()
    })
}

/// A tap of F5 runs F5's own shortcut on release and not the program.
#[test]
fn a_tap_runs_the_keys_own_shortcut() {
    let dir = TempDir::new();
    let marker = dir.path().join("ran");
    let mut app = app_with(&marker);
    let ctx = crate::testing::ui_context();
    frame(&ctx, &mut app, 0.0, vec![]);
    frame(&ctx, &mut app, 0.1, vec![]);
    let before = panels(&app);
    frame(&ctx, &mut app, 1.0, vec![f5(true, false)]);
    assert_eq!(panels(&app), before, "nothing yet while the key is down");
    frame(&ctx, &mut app, 1.1, vec![f5(false, false)]);
    frame(&ctx, &mut app, 1.2, vec![]);
    assert_ne!(panels(&app), before, "the release ran F5's shortcut");
    assert!(!wait_for(&marker), "a tap does not run the program");
}

/// F5 held past the long press runs the program once; its repeats and its release run nothing else.
#[test]
fn a_hold_runs_the_program_and_not_the_shortcut() {
    let dir = TempDir::new();
    let marker = dir.path().join("ran");
    let mut app = app_with(&marker);
    let ctx = crate::testing::ui_context();
    frame(&ctx, &mut app, 0.0, vec![]);
    frame(&ctx, &mut app, 0.1, vec![]);
    let before = panels(&app);
    frame(&ctx, &mut app, 1.0, vec![f5(true, false)]);
    frame(&ctx, &mut app, 1.0 + LONG_PRESS_KEY_SECONDS / 2.0, vec![f5(true, true)]);
    assert!(app.long_press_key.as_ref().is_some_and(|p| !p.fired));
    frame(&ctx, &mut app, 1.0 + LONG_PRESS_KEY_SECONDS + 0.01, vec![f5(true, true)]);
    assert!(wait_for(&marker), "the hold ran the program");
    frame(&ctx, &mut app, 2.0, vec![f5(true, true)]);
    frame(&ctx, &mut app, 2.1, vec![f5(false, false)]);
    frame(&ctx, &mut app, 2.2, vec![]);
    assert_eq!(panels(&app), before, "F5's shortcut did not run");
    assert!(app.long_press_key.is_none());
}

/// Without a program for F5 the key is the shortcut's at once, as upstream.
#[test]
fn without_a_program_the_press_runs_the_shortcut_at_once() {
    let dir = TempDir::new();
    let mut app = app_with(&dir.path().join("ran"));
    app.ui.long_press_keys.clear();
    let ctx = crate::testing::ui_context();
    frame(&ctx, &mut app, 0.0, vec![]);
    frame(&ctx, &mut app, 0.1, vec![]);
    let before = panels(&app);
    frame(&ctx, &mut app, 1.0, vec![f5(true, false)]);
    assert_ne!(panels(&app), before);
}

fn f6(pressed: bool, repeat: bool) -> Event {
    Event::Key { key: Key::F6, physical_key: Some(Key::F6), pressed, repeat, modifiers: Modifiers::NONE }
}

/// F6 held past the long press toggles couch mode once and its shortcut (the Color panel) does not
/// run; held again it toggles back.
#[test]
fn a_long_press_of_f6_toggles_couch_mode() {
    let dir = TempDir::new();
    let mut app = app_with(&dir.path().join("ran"));
    let ctx = crate::testing::ui_context();
    frame(&ctx, &mut app, 0.0, vec![]);
    frame(&ctx, &mut app, 0.1, vec![]);
    let before = panels(&app);
    assert!(!app.couch_mode);
    for (start, on) in [(1.0, true), (5.0, false)] {
        frame(&ctx, &mut app, start, vec![f6(true, false)]);
        frame(&ctx, &mut app, start + LONG_PRESS_KEY_SECONDS / 2.0, vec![f6(true, true)]);
        assert_eq!(app.couch_mode, !on, "not yet before the long press");
        frame(&ctx, &mut app, start + LONG_PRESS_KEY_SECONDS + 0.01, vec![f6(true, true)]);
        assert_eq!(app.couch_mode, on);
        frame(&ctx, &mut app, start + 1.0, vec![f6(true, true)]);
        assert_eq!(app.couch_mode, on, "the repeats toggle nothing more");
        frame(&ctx, &mut app, start + 1.1, vec![f6(false, false)]);
        frame(&ctx, &mut app, start + 1.2, vec![]);
        assert_eq!(app.couch_mode, on);
    }
    assert_eq!(panels(&app), before, "F6's shortcut did not run");
}

/// A short F6 keeps its own function (the Color panel) on release and leaves couch mode alone.
#[test]
fn a_tap_of_f6_keeps_its_own_function() {
    let dir = TempDir::new();
    let mut app = app_with(&dir.path().join("ran"));
    let ctx = crate::testing::ui_context();
    frame(&ctx, &mut app, 0.0, vec![]);
    frame(&ctx, &mut app, 0.1, vec![]);
    let before = panels(&app);
    frame(&ctx, &mut app, 1.0, vec![f6(true, false)]);
    assert_eq!(panels(&app), before, "nothing yet while the key is down");
    frame(&ctx, &mut app, 1.1, vec![f6(false, false)]);
    frame(&ctx, &mut app, 1.2, vec![]);
    assert_ne!(panels(&app), before, "the release ran F6's shortcut");
    assert!(!app.couch_mode);
}

/// A program that is not an own command still runs as a shell command line, beside `ui:`.
#[test]
fn a_ui_program_runs_the_command_and_not_a_shell() {
    let dir = TempDir::new();
    let marker = dir.path().join("ran");
    let mut app = app_with(&marker);
    run(&mut app, &format!("{UI_COMMAND_PREFIX}view.couchMode"));
    assert!(app.couch_mode);
    assert!(!wait_for(&marker));
}
