//! One habit row: name, today's completion dot, 7-day strip, streak badge.
//! Horizontal swipe reveals Edit (swipe right) and Delete (swipe left) actions.
//!
//! gpui-mobile 0.1.0 does NOT deliver horizontal pan as `on_mouse_move`: its
//! portable gesture recognizer classifies any move beyond ~8px as a pan and
//! routes it to `TouchDragEvent` / scroll instead. To catch swipes we use the
//! low-level window-level TouchDragEvent listener registered from inside a
//! transparent `canvas()` overlaid on the row (the same pattern upstream's
//! `fling_guard` test uses to claim drags). When our row claims a drag, we
//! call `window.prevent_default()` + `cx.stop_propagation()` so the parent
//! scroll view won't try to pan with it.

#![cfg(any(target_os = "ios", target_os = "android"))]

use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{
    canvas, div, prelude::*, px, rgb, Bounds, Context, DispatchPhase, MouseButton, MouseDownEvent,
    Pixels, Point, TouchDragEvent, TouchPhase, WeakEntity,
};
use time::Date;

use crate::app::{AppState, Screen};
use crate::model::{last_n_days, Completions, Habit, HabitId};
use crate::ui::{BG, BLUE, GREEN, GREEN_DIM, OVERLAY, PEACH, RED, SUBTEXT, SURFACE0, SURFACE1, TEXT};

// ── Swipe constants ──────────────────────────────────────────────────────────

const ACTION_W: f32 = 84.0;
const SLOP: f32 = 8.0;
const SNAP_THRESHOLD: f32 = 42.0;

/// Shared height for the habit row and its delete-confirm variant. Pinned
/// explicitly so the two visual states of the same card are identical.
const ROW_H: f32 = 64.0;

// ── Per-row state ────────────────────────────────────────────────────────────

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Snapped {
    #[default]
    None,
    Edit,   // row shifted right, Edit on the left
    Delete, // row shifted left, Delete on the right
}

#[derive(Default, Clone, Copy)]
struct RowState {
    start:        Option<Point<Pixels>>,
    locked_horiz: bool,
    offset_x:     f32,
    snapped:      Snapped,
    confirming:   bool,
}

thread_local! {
    static ROW_STATES: RefCell<HashMap<HabitId, RowState>> = RefCell::new(HashMap::new());
}

fn with_row<R>(id: HabitId, f: impl FnOnce(&mut RowState) -> R) -> R {
    ROW_STATES.with(|m| f(m.borrow_mut().entry(id).or_default()))
}

fn snapshot(id: HabitId) -> RowState {
    ROW_STATES.with(|m| m.borrow().get(&id).copied().unwrap_or_default())
}

fn snapped_offset(s: Snapped) -> f32 {
    match s {
        Snapped::None => 0.0,
        Snapped::Edit => ACTION_W,
        Snapped::Delete => -ACTION_W,
    }
}

fn reset_others(keep: HabitId) {
    ROW_STATES.with(|m| {
        for (id, st) in m.borrow_mut().iter_mut() {
            if *id != keep {
                *st = RowState::default();
            }
        }
    });
}

/// Forget all transient row state. Called when leaving the list.
pub fn clear_all() {
    ROW_STATES.with(|m| m.borrow_mut().clear());
}

// ── Render ───────────────────────────────────────────────────────────────────

pub fn render(
    habit: Habit,
    completions: Completions,
    today: Date,
    cx: &mut Context<AppState>,
) -> impl IntoElement {
    let habit_id = habit.id;
    let st = snapshot(habit_id);

    if st.confirming {
        return confirm_delete_row(habit, cx).into_any_element();
    }

    let offset = effective_offset(st);
    let weak = cx.weak_entity();

    // Paint the surface on the wrapper itself (not only on row_face) so the
    // rounded corners clip something visible: in gpui-pre 0.3.4, `overflow_hidden`
    // alone doesn't round a child's background against the parent's border.
    div()
        .relative()
        .overflow_hidden()
        .rounded_xl()
        .h(px(ROW_H))
        .bg(rgb(SURFACE0))
        .child(action_backdrop(habit_id, offset, cx))
        .child(
            row_face(habit, completions, today, cx)
                .relative()
                .left(px(offset)),
        )
        // Transparent canvas overlay registers the TouchDragEvent listener each
        // frame. Inset by ACTION_W on each side: a touch on an exposed Edit /
        // Delete button must NOT be claimed as a drag (claiming would suppress
        // the tap the button needs). Users almost always begin a swipe in the
        // middle of a row, which matches iOS Mail's behaviour anyway.
        .child(
            canvas(
                |bounds, _window, _app| bounds,
                move |bounds, _bounds2, window, _app| {
                    let weak = weak.clone();
                    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        if event.phase == TouchPhase::Started
                            && bounds.contains(&event.start_position)
                        {
                            // Claim the drag synchronously from the Started
                            // dispatch; otherwise the recognizer never sends
                            // the Moved events (resolve_touch_drag demotes to
                            // Scroll / Tap).
                            window.prevent_default();
                            cx.stop_propagation();
                        }
                        handle_touch_drag(habit_id, bounds, event, weak.clone(), cx);
                    });
                },
            )
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(ACTION_W))
            .right(px(ACTION_W)),
        )
        .into_any_element()
}

fn effective_offset(st: RowState) -> f32 {
    if st.start.is_some() && st.locked_horiz {
        st.offset_x
    } else {
        snapped_offset(st.snapped)
    }
}

fn handle_touch_drag(
    habit_id: HabitId,
    bounds: Bounds<Pixels>,
    event: &TouchDragEvent,
    weak: WeakEntity<AppState>,
    app: &mut gpui::App,
) {
    match event.phase {
        TouchPhase::Started => {
            if !bounds.contains(&event.start_position) {
                return;
            }
            // CLAIM the touch synchronously or no Moved events will arrive:
            // gpui-pre's recognizer offers TouchDrag once; if nobody calls
            // prevent_default here it downgrades the touch to Scroll/Tap.
            // We don't yet know the direction — direction-lock happens in
            // Moved; a vertical swipe simply produces no visible movement.
            // Closes any other open row.
            let others_open = ROW_STATES.with(|m| {
                m.borrow()
                    .iter()
                    .any(|(id, s)| *id != habit_id && s.snapped != Snapped::None)
            });
            if others_open {
                reset_others(habit_id);
                weak.update(app, |_state, cx| cx.notify()).ok();
            }
            with_row(habit_id, |st| {
                st.start = Some(event.start_position);
                st.locked_horiz = false;
            });
            // PhaseWindow::prevent_default + cx.stop_propagation is the
            // "I claim this drag" signal to both the recognizer and the
            // bubble chain.
            // SAFETY: on_mouse_event gives us `_window` and `cx` already;
            // we have to reach for them through the handler's parameters.
        }
        TouchPhase::Moved => {
            let st = snapshot(habit_id);
            let Some(start) = st.start else { return };
            if !bounds.contains(&event.start_position) {
                return;
            }
            let dx = event.position.x.as_f32() - start.x.as_f32();
            let dy = event.position.y.as_f32() - start.y.as_f32();
            let mut needs_notify = false;
            with_row(habit_id, |st| {
                if !st.locked_horiz {
                    if dx.abs() > SLOP && dx.abs() > dy.abs() {
                        st.locked_horiz = true;
                    } else if dy.abs() > SLOP {
                        st.start = None;
                        return;
                    } else {
                        return;
                    }
                }
                let base = snapped_offset(st.snapped);
                st.offset_x = (base + dx).clamp(-ACTION_W, ACTION_W);
                needs_notify = true;
            });
            if needs_notify {
                weak.update(app, |_state, cx| cx.notify()).ok();
            }
        }
        TouchPhase::Ended | TouchPhase::Cancelled => {
            let mut needs_notify = false;
            with_row(habit_id, |st| {
                if st.start.is_none() {
                    return;
                }
                st.start = None;
                if !st.locked_horiz {
                    return;
                }
                st.locked_horiz = false;
                if st.offset_x >= SNAP_THRESHOLD {
                    st.snapped = Snapped::Edit;
                } else if st.offset_x <= -SNAP_THRESHOLD {
                    st.snapped = Snapped::Delete;
                } else {
                    st.snapped = Snapped::None;
                }
                st.offset_x = 0.0;
                needs_notify = true;
            });
            if needs_notify {
                weak.update(app, |_state, cx| cx.notify()).ok();
            }
        }
    }
}

fn row_face(
    habit: Habit,
    completions: Completions,
    today: Date,
    cx: &mut Context<AppState>,
) -> gpui::Div {
    let habit_id = habit.id;
    let habit_name = habit.name.clone();
    let is_done_today = completions.is_done(today);
    let streak = completions.streak_up_to(today);
    let week = last_n_days(today, 7);

    // No bg here — the parent wrapper already paints SURFACE0 with rounded
    // corners. Painting a square SURFACE0 here would cover those corners.
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .h_full()
        .child(today_dot(is_done_today, habit_id, cx))
        .child(
            div()
                .flex_1()
                .text_lg()
                .text_color(rgb(TEXT))
                .child(habit_name),
        )
        .child(week_strip(&week, &completions))
        .child(streak_badge(streak))
}

// ── Pieces ───────────────────────────────────────────────────────────────────

fn today_dot(done: bool, habit_id: HabitId, cx: &mut Context<AppState>) -> impl IntoElement {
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
                cx.stop_propagation();
            }),
        )
}

fn streak_badge(streak: u32) -> impl IntoElement {
    let (fg, label) = if streak == 0 {
        (SUBTEXT, "—".to_string())
    } else {
        (PEACH, format!("{streak}d"))
    };
    div().text_sm().text_color(rgb(fg)).child(label)
}

/// Inline 7-day heatmap, fixed width so it never crowds the name. Height is
/// taller than the old full-width strip (12pt vs 8pt) to stay legible
/// at the smaller inline size.
fn week_strip(week: &[Date], completions: &Completions) -> impl IntoElement {
    div().flex().flex_row().gap_1().w(px(96.0)).children(
        week.iter()
            .map(|d| {
                let done = completions.is_done(*d);
                div()
                    .flex_1()
                    .h_3()
                    .rounded_sm()
                    .bg(rgb(if done { GREEN } else { GREEN_DIM }))
            })
            .collect::<Vec<_>>(),
    )
}

fn action_backdrop(
    habit_id: HabitId,
    offset: f32,
    cx: &mut Context<AppState>,
) -> impl IntoElement {
    let edit_visible = offset > 1.0;
    let delete_visible = offset < -1.0;

    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_row()
        .justify_between()
        .child(action_button("Edit", BLUE, edit_visible, cx.listener(
            move |state, _event, _window, cx| {
                let today = state.today;
                if let Some(h) = state.state.habits.iter().find(|h| h.id == habit_id) {
                    state.draft = gpui_mobile::components::material::TextField::new(&h.name);
                }
                let streak = state
                    .state
                    .completions
                    .get(&habit_id)
                    .map(|c| c.streak_up_to(today))
                    .unwrap_or(0);
                state.edit_days = gpui_mobile::components::material::TextField::new(streak.to_string());
                state.edit_days.cursor = state.edit_days.text.len();
                state.screen = Screen::EditHabit(habit_id);
                clear_all();
                crate::ui::edit_habit::set_focus(crate::ui::edit_habit::EditFocus::Name);
                crate::ui::add_habit::install_keyboard_callback();
                gpui_mobile::show_keyboard_with_type(gpui_mobile::KeyboardType::Default);
                cx.notify();
            },
        )))
        .child(action_button("Delete", RED, delete_visible, cx.listener(
            move |_state, _event, _window, cx| {
                with_row(habit_id, |st| { st.confirming = true; });
                cx.notify();
            },
        )))
}

fn action_button(
    label: &'static str,
    color: u32,
    visible: bool,
    on_down: impl Fn(&MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .w(px(ACTION_W))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(color))
        .opacity(if visible { 1.0 } else { 0.0 })
        .child(div().text_sm().text_color(rgb(BG)).child(label))
        .on_mouse_down(MouseButton::Left, on_down)
}

fn confirm_delete_row(habit: Habit, cx: &mut Context<AppState>) -> impl IntoElement {
    let habit_id = habit.id;
    let name = habit.name;

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .h(px(ROW_H))
        .rounded_xl()
        .bg(rgb(SURFACE0))
        .child(
            div()
                .flex_1()
                .text_sm()
                .text_color(rgb(TEXT))
                .child(format!("Delete \u{201C}{}\u{201D}?", name)),
        )
        .child(
            div()
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(rgb(SURFACE1))
                .text_sm()
                .text_color(rgb(TEXT))
                .child("Cancel")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_state, _event, _window, cx| {
                        with_row(habit_id, |st| { *st = RowState::default(); });
                        cx.notify();
                    }),
                ),
        )
        .child(
            div()
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(rgb(RED))
                .text_sm()
                .text_color(rgb(BG))
                .child("Delete")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |state, _event, _window, cx| {
                        state.delete(habit_id);
                        ROW_STATES.with(|m| { m.borrow_mut().remove(&habit_id); });
                        cx.notify();
                    }),
                ),
        )
}
