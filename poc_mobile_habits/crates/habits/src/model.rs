//! Pure habit data model: no I/O, no gpui types.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use time::Date;

pub type HabitId = u32;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Habit {
    pub id:         HabitId,
    pub name:       String,
    pub created_on: Date,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Completions(pub BTreeSet<Date>);

impl Completions {
    pub fn is_done(&self, day: Date) -> bool { self.0.contains(&day) }

    /// Toggle the completion on `day`. Returns the new state.
    pub fn toggle(&mut self, day: Date) -> bool {
        if self.0.remove(&day) {
            false
        } else {
            self.0.insert(day);
            true
        }
    }

    /// Current streak counting back from `today`, stopping at the first gap.
    pub fn streak_up_to(&self, today: Date) -> u32 {
        let mut n = 0u32;
        let mut d = today;
        while self.0.contains(&d) {
            n += 1;
            match d.previous_day() {
                Some(prev) => d = prev,
                None => break,
            }
        }
        n
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct State {
    pub habits:      Vec<Habit>,
    pub completions: std::collections::BTreeMap<HabitId, Completions>,
    pub next_id:     HabitId,
}

impl State {
    pub fn with_preset(today: Date) -> Self {
        let presets = ["Read", "Walk 20 min", "Hydrate", "Stretch", "Meditate"];
        let mut s = State::default();
        for name in presets {
            let id = s.next_id;
            s.habits.push(Habit { id, name: name.into(), created_on: today });
            s.completions.insert(id, Completions::default());
            s.next_id += 1;
        }
        s
    }

    pub fn add_habit(&mut self, name: impl Into<String>, today: Date) -> HabitId {
        let id = self.next_id;
        self.habits.push(Habit { id, name: name.into(), created_on: today });
        self.completions.insert(id, Completions::default());
        self.next_id += 1;
        id
    }

    /// Remove a habit and all its recorded completions. No-op if unknown.
    pub fn delete_habit(&mut self, id: HabitId) {
        self.habits.retain(|h| h.id != id);
        self.completions.remove(&id);
    }

    /// Rename a habit. Caller trims and validates non-empty; no-op if unknown
    /// or if the new name is empty after trimming.
    pub fn rename_habit(&mut self, id: HabitId, new_name: impl Into<String>) {
        let new_name = new_name.into();
        if new_name.trim().is_empty() { return; }
        if let Some(h) = self.habits.iter_mut().find(|h| h.id == id) {
            h.name = new_name;
        }
    }

    /// Toggle completion for an arbitrary day (not just today). Returns the
    /// new state (true = done) or None if the habit is unknown.
    pub fn toggle_day(&mut self, id: HabitId, day: Date) -> Option<bool> {
        self.completions.get_mut(&id).map(|c| c.toggle(day))
    }

    /// Rewrite this habit's completions so the trailing `n` days (ending at
    /// `today`) are marked done and nothing else is. Used by the Edit-Habit
    /// screen's streak stepper — the user picks a streak length directly.
    /// Older history is cleared.
    pub fn set_streak(&mut self, id: HabitId, today: Date, n: u32) {
        let Some(c) = self.completions.get_mut(&id) else { return };
        c.0.clear();
        let mut d = today;
        for _ in 0..n {
            c.0.insert(d);
            match d.previous_day() {
                Some(prev) => d = prev,
                None => break,
            }
        }
    }
}

/// `n` days ending at `today`, oldest first. `n` must be > 0.
pub fn last_n_days(today: Date, n: u32) -> Vec<Date> {
    (0..n)
        .rev()
        .filter_map(|back| back_n_days(today, back))
        .collect()
}

fn back_n_days(today: Date, back: u32) -> Option<Date> {
    let mut d = today;
    for _ in 0..back {
        d = d.previous_day()?;
    }
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn toggle_flips_state() {
        let mut c = Completions::default();
        let d = date!(2026 - 12 - 09);
        assert!(!c.is_done(d));
        assert!(c.toggle(d));
        assert!(c.is_done(d));
        assert!(!c.toggle(d));
        assert!(!c.is_done(d));
    }

    #[test]
    fn streak_counts_contiguous_days_back_from_today() {
        let today = date!(2026 - 12 - 09);
        let mut c = Completions::default();
        for d in last_n_days(today, 5) {
            c.toggle(d);
        }
        assert_eq!(c.streak_up_to(today), 5);
    }

    #[test]
    fn streak_stops_at_gap() {
        let today = date!(2026 - 12 - 09);
        let mut c = Completions::default();
        c.toggle(today);
        c.toggle(today.previous_day().unwrap());
        // Skip two days back — leave gap.
        c.toggle(date!(2026 - 12 - 04));
        assert_eq!(c.streak_up_to(today), 2);
    }

    #[test]
    fn preset_seeds_five_habits_each_with_empty_completions() {
        let s = State::with_preset(date!(2026 - 12 - 09));
        assert_eq!(s.habits.len(), 5);
        assert_eq!(s.next_id, 5);
        for h in &s.habits {
            assert!(s.completions[&h.id].0.is_empty());
        }
    }

    #[test]
    fn delete_habit_removes_habit_and_its_completions() {
        let today = date!(2026 - 12 - 09);
        let mut s = State::with_preset(today);
        let id = s.habits[2].id;
        s.completions.get_mut(&id).unwrap().toggle(today);
        s.delete_habit(id);
        assert!(s.habits.iter().all(|h| h.id != id));
        assert!(!s.completions.contains_key(&id));
    }

    #[test]
    fn delete_habit_is_noop_for_unknown_id() {
        let mut s = State::with_preset(date!(2026 - 12 - 09));
        let before = s.habits.len();
        s.delete_habit(999);
        assert_eq!(s.habits.len(), before);
    }

    #[test]
    fn rename_habit_updates_name_and_ignores_empty() {
        let mut s = State::with_preset(date!(2026 - 12 - 09));
        let id = s.habits[0].id;
        s.rename_habit(id, "  Read 10 pages  ");
        assert_eq!(s.habits[0].name, "  Read 10 pages  ");
        s.rename_habit(id, "   ");
        assert_eq!(s.habits[0].name, "  Read 10 pages  ");
        s.rename_habit(id, "");
        assert_eq!(s.habits[0].name, "  Read 10 pages  ");
    }

    #[test]
    fn set_streak_marks_trailing_n_days_and_clears_rest() {
        let today = date!(2026 - 12 - 09);
        let mut s = State::with_preset(today);
        let id = s.habits[0].id;
        // Pre-fill some scattered completions.
        s.toggle_day(id, date!(2026 - 11 - 01));
        s.toggle_day(id, date!(2026 - 10 - 20));
        s.set_streak(id, today, 3);
        assert_eq!(s.completions[&id].streak_up_to(today), 3);
        assert_eq!(s.completions[&id].0.len(), 3);
        s.set_streak(id, today, 0);
        assert!(s.completions[&id].0.is_empty());
    }

    #[test]
    fn toggle_day_flips_arbitrary_date() {
        let today = date!(2026 - 12 - 09);
        let mut s = State::with_preset(today);
        let id = s.habits[0].id;
        let earlier = date!(2026 - 12 - 05);
        assert_eq!(s.toggle_day(id, earlier), Some(true));
        assert!(s.completions[&id].is_done(earlier));
        assert_eq!(s.toggle_day(id, earlier), Some(false));
        assert!(!s.completions[&id].is_done(earlier));
        assert_eq!(s.toggle_day(999, earlier), None);
    }

    #[test]
    fn last_n_days_is_ordered_oldest_first() {
        let today = date!(2026 - 12 - 09);
        let days = last_n_days(today, 7);
        assert_eq!(days.len(), 7);
        assert_eq!(*days.first().unwrap(), date!(2026 - 12 - 03));
        assert_eq!(*days.last().unwrap(), today);
    }
}
