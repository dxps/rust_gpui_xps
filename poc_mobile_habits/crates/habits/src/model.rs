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
    fn last_n_days_is_ordered_oldest_first() {
        let today = date!(2026 - 12 - 09);
        let days = last_n_days(today, 7);
        assert_eq!(days.len(), 7);
        assert_eq!(*days.first().unwrap(), date!(2026 - 12 - 03));
        assert_eq!(*days.last().unwrap(), today);
    }
}
