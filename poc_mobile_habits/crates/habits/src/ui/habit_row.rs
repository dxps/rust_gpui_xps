//! One habit row: name, today's completion dot, 7-day strip, streak badge.

#![cfg(any(target_os = "ios", target_os = "android"))]

use gpui::{div, prelude::*, rgb, Context, MouseButton};
use time::Date;

use crate::app::AppState;
use crate::model::{last_n_days, Completions, Habit};
use crate::ui::{GREEN, GREEN_DIM, OVERLAY, PEACH, SUBTEXT, SURFACE0, SURFACE1, TEXT};

pub fn render(
    habit: Habit,
    completions: Completions,
    today: Date,
    cx: &mut Context<AppState>,
) -> impl IntoElement {
    let habit_id = habit.id;
    let habit_name = habit.name.clone();
    let is_done_today = completions.is_done(today);
    let streak = completions.streak_up_to(today);
    let week = last_n_days(today, 7);

    div()
        .flex()
        .flex_col()
        .gap_3()
        .px_4()
        .py_4()
        .rounded_xl()
        .bg(rgb(SURFACE0))
        // Top row: dot + name + streak
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(today_dot(is_done_today, habit_id, cx))
                .child(
                    div()
                        .flex_1()
                        .text_lg()
                        .text_color(rgb(TEXT))
                        .child(habit_name),
                )
                .child(streak_badge(streak)),
        )
        // Bottom row: 7-day strip
        .child(week_strip(&week, &completions))
}

fn today_dot(done: bool, habit_id: crate::model::HabitId, cx: &mut Context<AppState>) -> impl IntoElement {
    let (bg, border) = if done { (GREEN, GREEN) } else { (SURFACE1, OVERLAY) };

    div()
        .size_10()
        .rounded_full()
        .bg(rgb(bg))
        .border_2()
        .border_color(rgb(border))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |state, _event, _window, cx| {
                state.toggle_today(habit_id);
                cx.notify();
            }),
        )
}

fn streak_badge(streak: u32) -> impl IntoElement {
    let (fg, label) = if streak == 0 {
        (SUBTEXT, "—".to_string())
    } else {
        (PEACH, format!("{streak}d"))
    };
    div()
        .text_sm()
        .text_color(rgb(fg))
        .child(label)
}

fn week_strip(week: &[Date], completions: &Completions) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_1()
        .children(
            week.iter()
                .map(|d| {
                    let done = completions.is_done(*d);
                    div()
                        .flex_1()
                        .h_2()
                        .rounded_sm()
                        .bg(rgb(if done { GREEN } else { GREEN_DIM }))
                })
                .collect::<Vec<_>>(),
        )
}
