//! A key with a long-press command (`UiState::long_press_keys`, local build): a tap keeps the
//! key's own shortcut, which then runs when the key is let go; held for [`LONG_PRESS_KEY_SECONDS`]
//! it runs the configured program instead (F5 → `6b-save-sync`, which saves the document over the
//! control channel and syncs the course files). The key's press and repeats are taken out of the
//! window's raw input while it is down, before egui and the keymap read them, so a hold never runs
//! the shortcut; a tap puts the press back in front of its release.

use egui::{Event, Key, Modifiers};

use super::VectorcraftApp;

/// Held this long, the key runs its program.
pub(crate) const LONG_PRESS_KEY_SECONDS: f64 = 0.4;

/// A program that starts with this is one of the app's own commands (`ui:view.couchMode`), run
/// by the UI instead of a shell.
pub(crate) const UI_COMMAND_PREFIX: &str = "ui:";

/// A long-press key held down.
pub(crate) struct PressedKey {
    key: Key,
    /// The press held back, replayed for a tap.
    press: Event,
    /// The viewport that saw the press.
    viewport: egui::ViewportId,
    since: f64,
    fired: bool,
}

/// The program of `key`, when it has one.
fn program_for(app: &VectorcraftApp, key: Key) -> Option<String> {
    app.ui.long_press_keys.iter().find(|(name, _)| Key::from_name(name) == Some(key)).map(|(_, p)| p.clone())
}

/// A text field or a dialog has the keys: they are its own.
fn keys_are_taken(app: &VectorcraftApp, ctx: &egui::Context) -> bool {
    ctx.egui_wants_keyboard_input() || app.ui.palette_open || app.any_dialog_open()
}

/// Takes the presses of a long-press key out of a window's raw input.
pub(crate) fn filter(app: &mut VectorcraftApp, ctx: &egui::Context, raw: &mut egui::RawInput) {
    let viewport = raw.viewport_id;
    let lost = !raw.focused || raw.events.iter().any(|e| matches!(e, Event::WindowFocused(false)));
    if app.long_press_key.is_none() && (lost || app.ui.long_press_keys.is_empty() || !raw.events.iter().any(|e| matches!(e, Event::Key { .. }))) {
        return;
    }
    let taken = keys_are_taken(app, ctx);
    let now = raw.time.unwrap_or_else(|| ctx.input(|i| i.time));
    let mut out = Vec::with_capacity(raw.events.len() + 1);
    for event in std::mem::take(&mut raw.events) {
        let Event::Key { key, pressed, repeat, modifiers, .. } = event else {
            out.push(event);
            continue;
        };
        if app.long_press_key.as_ref().is_some_and(|p| p.key == key && p.viewport == viewport) {
            if !pressed && let Some(held) = app.long_press_key.take() && !held.fired && !taken {
                // A tap: the key's own shortcut, as its press would have run it.
                out.push(held.press);
                out.push(event);
            }
        } else if pressed && !repeat && modifiers == Modifiers::NONE && !taken && !lost && app.long_press_key.is_none() && program_for(app, key).is_some() {
            app.long_press_key = Some(PressedKey { key, press: event, viewport, since: now, fired: false });
        } else {
            out.push(event);
        }
    }
    raw.events = out;
    // A release that goes to another window ends the hold without running anything.
    if lost && app.long_press_key.as_ref().is_some_and(|p| p.viewport == viewport) {
        app.long_press_key = None;
    }
}

/// Once per pass: runs the program of a key held long enough.
pub(super) fn follow(app: &mut VectorcraftApp, ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    let Some(held) = app.long_press_key.as_mut().filter(|p| !p.fired) else { return };
    let left = held.since + LONG_PRESS_KEY_SECONDS - now;
    if left <= 0.0 {
        held.fired = true;
        let key = held.key;
        if let Some(program) = program_for(app, key) {
            run(app, &program);
        }
    } else if left.is_finite() {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
    }
}

/// Runs `program`: an own command (`ui:<id>`), else a shell command line started without waiting
/// for it.
fn run(app: &mut VectorcraftApp, program: &str) {
    match program.strip_prefix(UI_COMMAND_PREFIX) {
        Some(id) => crate::menus::invoke(app, id, serde_json::json!({})),
        None => spawn(app, program),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn(app: &mut VectorcraftApp, program: &str) {
    match std::process::Command::new("sh").arg("-c").arg(program).stdin(std::process::Stdio::null()).spawn() {
        Ok(mut child) => {
            app.status(format!("Running {program}…"));
            // Reaped off the UI thread; its exit status is the program's own business.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => app.status(format!("{program}: {e}")),
    }
}

#[cfg(target_arch = "wasm32")]
fn spawn(app: &mut VectorcraftApp, program: &str) {
    app.status(format!("{program}: not available on the web"));
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
