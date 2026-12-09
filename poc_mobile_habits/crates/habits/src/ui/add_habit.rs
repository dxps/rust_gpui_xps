//! Add-Habit screen — a single text field for the habit name plus Save and
//! Cancel. Exercises `gpui-mobile`'s IME path (upstream README flags IME
//! composition as incomplete — findings land in the project README).

#![cfg(any(target_os = "ios", target_os = "android"))]

use std::cell::RefCell;

use gpui::{div, prelude::*, rgb, Context, MouseButton, Window};
use gpui_mobile::components::material::{MaterialTheme, TextField, TextInput};
use gpui_mobile::KeyboardType;

use crate::app::{AppState, Screen};
use crate::ui::{BG, GREEN, OVERLAY, RED, SUBTEXT, SURFACE0, TEXT};

// ── IME plumbing ─────────────────────────────────────────────────────────────

thread_local! {
    /// Text the keyboard has delivered since the last render, to be drained
    /// into the focused field. Mirrors upstream example/src/screens/form.rs.
    /// `pub(crate)` so edit_habit's numeric variant can read the same queue.
    pub(crate) static PENDING_TEXT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Wire the gpui-mobile keyboard callback. Call once when entering the screen.
pub fn install_keyboard_callback() {
    gpui_mobile::set_text_input_callback(Some(Box::new(|text: &str| {
        PENDING_TEXT.with(|pending| pending.borrow_mut().push(text.to_string()));
    })));
    gpui_mobile::TEXT_INPUT_DIRTY.store(true, std::sync::atomic::Ordering::Release);
}

/// Hide the keyboard and tear down the callback. Call when leaving the screen.
pub fn clear_callback_and_hide() {
    gpui_mobile::hide_keyboard();
    gpui_mobile::set_text_input_callback(None);
}

/// Drain queued text into the draft field. Must run BEFORE the view borrows
/// `draft`, so `AppState::render` calls it first. Returns true if the user
/// pressed Enter (treated as Submit for this single-line field).
pub fn drain_into(draft: &mut TextField) -> bool {
    let mut submit = false;
    PENDING_TEXT.with(|pending| {
        let texts: Vec<String> = pending.borrow_mut().drain(..).collect();
        for text in texts {
            match text.as_str() {
                "\x08"       => draft.delete_at_cursor(),
                "\x1b[D"     => draft.move_cursor_left(),
                "\x1b[C"     => draft.move_cursor_right(),
                "\x1b[H"     => draft.move_cursor_to_start(),
                "\x1b[F"     => draft.move_cursor_to_end(),
                "\n" | "\r"  => submit = true,
                other        => draft.insert_at_cursor(other),
            }
        }
    });
    submit
}

// ── View ─────────────────────────────────────────────────────────────────────

pub fn render(state: &mut AppState, _window: &mut Window, cx: &mut Context<AppState>) -> impl IntoElement {
    let theme = MaterialTheme::dark();
    let draft = &state.draft;

    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(rgb(BG))
        .pt_12()
        .px_4()
        .gap_6()
        .child(
            div()
                .text_2xl()
                .text_color(rgb(TEXT))
                .child("New habit"),
        )
        .child(
            TextInput::<AppState>::new("new-habit-name", theme)
                .label("Name")
                .value(&draft.text)
                .cursor(draft.cursor)
                .selection(draft.selection)
                // Placeholder intentionally omitted: gpui-mobile 0.1.0 renders
                // the placeholder in the full text color, indistinguishable
                // from a real value (see README > IME findings).
                .keyboard_type(KeyboardType::Default)
                .focused(true)
                .on_tap_notify(|_event| {
                    install_keyboard_callback();
                    gpui_mobile::show_keyboard_with_type(KeyboardType::Default);
                })
                .render(cx),
        )
        .child(
            div()
                .text_sm()
                .text_color(rgb(SUBTEXT))
                .child(if draft.text.is_empty() {
                    "e.g. Read 10 pages".to_string()
                } else {
                    format!("{} chars", draft.text.chars().count())
                }),
        )
        .child(action_row(draft.text.trim().is_empty(), cx))
}

fn action_row(save_disabled: bool, cx: &mut Context<AppState>) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_3()
        .mt_4()
        .child(cancel_button(cx))
        .child(save_button(save_disabled, cx))
}

fn save_button(disabled: bool, cx: &mut Context<AppState>) -> impl IntoElement {
    let (bg, fg) = if disabled { (SURFACE0, OVERLAY) } else { (GREEN, BG) };
    let mut btn = div()
        .flex_1()
        .h_12()
        .rounded_lg()
        .bg(rgb(bg))
        .flex()
        .items_center()
        .justify_center()
        .text_lg()
        .text_color(rgb(fg))
        .child("Save");
    if !disabled {
        btn = btn.on_mouse_down(
            MouseButton::Left,
            cx.listener(|state, _event, _window, cx| {
                let name = state.draft.text.trim().to_string();
                if !name.is_empty() {
                    state.add_new(name);
                }
                state.draft = TextField::new("");
                state.screen = Screen::List;
                clear_callback_and_hide();
                cx.notify();
            }),
        );
    }
    btn
}

fn cancel_button(cx: &mut Context<AppState>) -> impl IntoElement {
    div()
        .flex_1()
        .h_12()
        .rounded_lg()
        .bg(rgb(SURFACE0))
        .flex()
        .items_center()
        .justify_center()
        .text_lg()
        .text_color(rgb(RED))
        .child("Cancel")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|state, _event, _window, cx| {
                state.draft = TextField::new("");
                state.screen = Screen::List;
                clear_callback_and_hide();
                cx.notify();
            }),
        )
}
