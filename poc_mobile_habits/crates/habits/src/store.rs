//! Tiny JSON persistence for the habit state.

use std::{fs, io, path::Path};

use time::OffsetDateTime;

use crate::model::State;

pub fn load_or_seed(path: &Path) -> io::Result<State> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<State>(&bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let today = OffsetDateTime::now_utc().date();
            let seeded = State::with_preset(today);
            save(path, &seeded)?;
            Ok(seeded)
        }
        Err(e) => Err(e),
    }
}

pub fn save(path: &Path, state: &State) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(state)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn save_then_load_roundtrips_state() {
        let dir = tempdir_in_scratch();
        let path = dir.join("habits.json");
        let mut s = State::with_preset(date!(2026 - 12 - 09));
        let id = s.habits[0].id;
        s.completions.get_mut(&id).unwrap().toggle(date!(2026 - 12 - 09));
        save(&path, &s).unwrap();

        let loaded = serde_json::from_slice::<State>(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(loaded, s);
    }

    #[test]
    fn load_or_seed_creates_file_when_missing() {
        let dir = tempdir_in_scratch();
        let path = dir.join("fresh.json");
        assert!(!path.exists());
        let s = load_or_seed(&path).unwrap();
        assert_eq!(s.habits.len(), 5);
        assert!(path.exists());
    }

    fn tempdir_in_scratch() -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!(
            "poc_mobile_habits_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }
}
