//! Root view — scrollable list of habits with a header that includes a
//! "+" button for opening the Add-Habit screen.

#![cfg(any(target_os = "ios", target_os = "android"))]

use gpui::{div, prelude::*, rgb, Context, MouseButton, Window};

use crate::app::{AppState, Screen};
use crate::ui::{add_habit, habit_row, BG, BLUE, SUBTEXT, TEXT};

pub fn render(state: &mut AppState, _window: &mut Window, cx: &mut Context<AppState>) -> impl IntoElement {
    let today = state.today;
    let habit_count = state.state.habits.len();

    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(rgb(BG))
        .pt_12() // leave room for the status bar; proper safe-area handling is TBD
        .child(header(habit_count, today, cx))
        .child(
            // NOTE: no overflow_y_scroll here. gpui-mobile 0.1.0 routes
            // TouchPhase::Moved events to the scroll recognizer, not to
            // `on_mouse_move` handlers on child rows, so a scrolling list
            // swallows horizontal swipe-to-reveal gestures. See README.
            div()
                .flex()
                .flex_col()
                .gap_3()
                .px_4()
                .pb_8()
                .flex_1()
                .children(
                    state
                        .state
                        .habits
                        .iter()
                        .map(|habit| {
                            let completions = state
                                .state
                                .completions
                                .get(&habit.id)
                                .cloned()
                                .unwrap_or_default();
                            habit_row::render(habit.clone(), completions, today, cx)
                        })
                        .collect::<Vec<_>>(),
                ),
        )
}

fn header(habit_count: usize, today: time::Date, cx: &mut Context<AppState>) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_end()
        .gap_3()
        .px_4()
        .pb_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .flex_1()
                .child(
                    div()
                        .text_2xl()
                        .text_color(rgb(TEXT))
                        .child("Habits"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(SUBTEXT))
                        .child(format!("{} habits · {}", habit_count, today)),
                ),
        )
        .child(plus_button(cx))
}

fn plus_button(cx: &mut Context<AppState>) -> impl IntoElement {
    div()
        .size_10()
        .rounded_full()
        .bg(rgb(BLUE))
        .flex()
        .items_center()
        .justify_center()
        .text_xl()
        .text_color(rgb(BG))
        .child("+")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|state, _event, _window, cx| {
                state.screen = Screen::AddHabit;
                state.draft = gpui_mobile::components::material::TextField::new("");
                // Pop the keyboard immediately so the user can start typing.
                add_habit::install_keyboard_callback();
                gpui_mobile::show_keyboard_with_type(gpui_mobile::KeyboardType::Default);
                cx.notify();
            }),
        )
}
