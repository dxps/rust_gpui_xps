//! Root view — a scrollable list of habits with a small header.

#![cfg(any(target_os = "ios", target_os = "android"))]

use gpui::{div, prelude::*, rgb, Context, Window};

use crate::app::AppState;
use crate::ui::{habit_row, BG, SUBTEXT, TEXT};

pub fn render(state: &mut AppState, _window: &mut Window, cx: &mut Context<AppState>) -> impl IntoElement {
    let today = state.today;
    let habit_count = state.state.habits.len();

    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(rgb(BG))
        .pt_12() // leave room for the status bar; proper safe-area handling is TBD
        .child(header(habit_count, today))
        .child(
            div()
                .id("habit-list")
                .flex()
                .flex_col()
                .gap_3()
                .px_4()
                .pb_8()
                .flex_1()
                .overflow_y_scroll()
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

fn header(habit_count: usize, today: time::Date) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .px_4()
        .pb_4()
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
                .child(format!(
                    "{} habits · {}",
                    habit_count,
                    today
                )),
        )
}
