//! Edit-Habit screen: rename a habit and adjust its current done-streak via
//! a numeric stepper ( [-] [ N ] [+] ). N is the count of consecutive days
//! (ending today) the habit will be marked done on Save; older history is
//! cleared. The N input accepts non-negative integers only.

#![cfg(any(target_os = "ios", target_os = "android"))]

use std::cell::Cell;

use gpui::{div, prelude::*, rgb, Context, MouseButton, Window};
use gpui_mobile::components::material::{MaterialTheme, TextField, TextInput};
use gpui_mobile::KeyboardType;

use crate::app::{AppState, Screen};
use crate::model::HabitId;
use crate::ui::add_habit;
use crate::ui::{BG, BLUE, GREEN, OVERLAY, RED, SUBTEXT, SURFACE0, SURFACE1, TEXT};

// ── Which field the IME is currently writing into ────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditFocus {
    Name,
    Days,
}

thread_local! {
    static FOCUS: Cell<EditFocus> = const { Cell::new(EditFocus::Name) };
}

pub fn set_focus(focus: EditFocus) {
    FOCUS.with(|f| f.set(focus));
}

pub fn current_focus() -> EditFocus {
    FOCUS.with(|f| f.get())
}

/// Numeric variant of `add_habit::drain_into`: only accepts digit characters,
/// ignores everything else (NumberPad can still surface the occasional stray
/// via emoji / dictation). Backspace, cursor keys, and Enter are honoured.
pub fn drain_digits_into(field: &mut TextField) -> bool {
    use std::sync::atomic::Ordering;
    let mut submit = false;
    add_habit::PENDING_TEXT.with(|pending| {
        let texts: Vec<String> = pending.borrow_mut().drain(..).collect();
        for text in texts {
            match text.as_str() {
                "\x08"       => field.delete_at_cursor(),
                "\x1b[D"     => field.move_cursor_left(),
                "\x1b[C"     => field.move_cursor_right(),
                "\x1b[H"     => field.move_cursor_to_start(),
                "\x1b[F"     => field.move_cursor_to_end(),
                "\n" | "\r"  => submit = true,
                other        => {
                    let digits: String = other.chars().filter(|c| c.is_ascii_digit()).collect();
                    if !digits.is_empty() {
                        field.insert_at_cursor(&digits);
                        // Trim leading zeros so "007" becomes "7"; "" stays "".
                        let trimmed = field.text.trim_start_matches('0').to_string();
                        let new_text = if trimmed.is_empty() { "0".to_string() } else { trimmed };
                        if new_text != field.text {
                            let cursor = new_text.len();
                            *field = TextField::new(new_text);
                            field.cursor = cursor;
                        }
                    }
                }
            }
        }
    });
    // Keep the atomic in sync so gpui-mobile keeps pumping the callback.
    gpui_mobile::TEXT_INPUT_DIRTY.store(true, Ordering::Release);
    submit
}

// ── Render ───────────────────────────────────────────────────────────────────

pub fn render(
    habit_id: HabitId,
    state: &mut AppState,
    _window: &mut Window,
    cx: &mut Context<AppState>,
) -> impl IntoElement {
    let theme = MaterialTheme::dark();
    let draft = &state.draft;
    let days = &state.edit_days;
    let save_disabled = draft.text.trim().is_empty();

    let original_name = state
        .state
        .habits
        .iter()
        .find(|h| h.id == habit_id)
        .map(|h| h.name.clone())
        .unwrap_or_default();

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
                .child(format!("Edit \u{201C}{}\u{201D}", original_name)),
        )
        .child(
            TextInput::<AppState>::new("edit-habit-name", theme.clone())
                .label("Name")
                .value(&draft.text)
                .cursor(draft.cursor)
                .selection(draft.selection)
                .keyboard_type(KeyboardType::Default)
                .focused(current_focus() == EditFocus::Name)
                .on_tap_notify(|_event| {
                    set_focus(EditFocus::Name);
                    add_habit::install_keyboard_callback();
                    gpui_mobile::show_keyboard_with_type(KeyboardType::Default);
                })
                .render(cx),
        )
        .child(
            div()
                .text_sm()
                .text_color(rgb(SUBTEXT))
                .child("Done-streak — today and the N-1 days before it"),
        )
        .child(streak_stepper(&days.text, days.cursor, days.selection, theme, cx))
        .child(action_row(habit_id, save_disabled, cx))
}

fn streak_stepper(
    value: &str,
    cursor: usize,
    selection: Option<(usize, usize)>,
    theme: MaterialTheme,
    cx: &mut Context<AppState>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(step_button("−", cx.listener(|state, _event, _window, cx| {
            let n = state.edit_days.text.parse::<u32>().unwrap_or(0);
            let next = n.saturating_sub(1);
            state.edit_days = TextField::new(next.to_string());
            state.edit_days.cursor = state.edit_days.text.len();
            cx.notify();
        })))
        .child(
            div().flex_1().child(
                TextInput::<AppState>::new("edit-habit-days", theme)
                    .label("Days")
                    .value(value)
                    .cursor(cursor)
                    .selection(selection)
                    .keyboard_type(KeyboardType::NumberPad)
                    .focused(current_focus() == EditFocus::Days)
                    .on_tap_notify(|_event| {
                        set_focus(EditFocus::Days);
                        add_habit::install_keyboard_callback();
                        gpui_mobile::show_keyboard_with_type(KeyboardType::NumberPad);
                    })
                    .render(cx),
            ),
        )
        .child(step_button("+", cx.listener(|state, _event, _window, cx| {
            let n = state.edit_days.text.parse::<u32>().unwrap_or(0);
            let next = n.saturating_add(1);
            state.edit_days = TextField::new(next.to_string());
            state.edit_days.cursor = state.edit_days.text.len();
            cx.notify();
        })))
}

fn step_button(
    glyph: &'static str,
    on_down: impl Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .size_12()
        .rounded_lg()
        .bg(rgb(SURFACE1))
        .flex()
        .items_center()
        .justify_center()
        .text_xl()
        .text_color(rgb(TEXT))
        .child(glyph)
        .on_mouse_down(MouseButton::Left, on_down)
}

fn action_row(habit_id: HabitId, save_disabled: bool, cx: &mut Context<AppState>) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_3()
        .mt_4()
        .child(cancel_button(cx))
        .child(delete_button(habit_id, cx))
        .child(save_button(habit_id, save_disabled, cx))
}

fn save_button(habit_id: HabitId, disabled: bool, cx: &mut Context<AppState>) -> impl IntoElement {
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
            cx.listener(move |state, _event, _window, cx| {
                let name = state.draft.text.trim().to_string();
                if !name.is_empty() {
                    let n = state.edit_days.text.parse::<u32>().unwrap_or(0);
                    state.rename(habit_id, name);
                    state.set_streak(habit_id, n);
                }
                state.draft = TextField::new("");
                state.edit_days = TextField::new("");
                state.screen = Screen::List;
                add_habit::clear_callback_and_hide();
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
        .text_color(rgb(BLUE))
        .child("Cancel")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|state, _event, _window, cx| {
                state.draft = TextField::new("");
                state.edit_days = TextField::new("");
                state.screen = Screen::List;
                add_habit::clear_callback_and_hide();
                cx.notify();
            }),
        )
}

fn delete_button(habit_id: HabitId, cx: &mut Context<AppState>) -> impl IntoElement {
    div()
        .flex_1()
        .h_12()
        .rounded_lg()
        .bg(rgb(SURFACE1))
        .flex()
        .items_center()
        .justify_center()
        .text_lg()
        .text_color(rgb(RED))
        .child("Delete")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |state, _event, _window, cx| {
                state.delete(habit_id);
                state.draft = TextField::new("");
                state.edit_days = TextField::new("");
                state.screen = Screen::List;
                add_habit::clear_callback_and_hide();
                cx.notify();
            }),
        )
}
