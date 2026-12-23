//! All tournaments in one JSON file, rewritten after every change.

use std::{fs, io, path::PathBuf, sync::Mutex};

use op_core::{views, Error, History, Player, Tournament, View};

pub struct Store {
    path: PathBuf,
    all: Mutex<Vec<Tournament>>,
    /// Taken only while `all` is held.
    history: Mutex<History>,
}

impl Store {
    /// A file that exists but cannot be read is an error, never an empty list:
    /// the next save would overwrite it.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let all = match fs::read(&path) {
            Ok(bytes) => {
                let all: Vec<Tournament> = serde_json::from_slice(&bytes)?;
                if !all.iter().all(Tournament::consistent) {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "inconsistent tournament file"));
                }
                all
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        Ok(Store { path, all: Mutex::new(all), history: Mutex::default() })
    }

    pub fn views(&self) -> Result<Vec<View>, String> {
        Ok(views(&self.all.lock().map_err(|e| e.to_string())?))
    }

    pub fn read<T>(&self, index: usize, f: impl FnOnce(&Tournament) -> T) -> Result<T, String> {
        let all = self.all.lock().map_err(|e| e.to_string())?;
        all.get(index).map(f).ok_or_else(|| Error::NoSuchEntry.code())
    }

    /// Applies a change to a copy and keeps it only once it is on disk.
    pub fn change(
        &self,
        apply: impl FnOnce(&mut Vec<Tournament>) -> Result<(), Error>,
    ) -> Result<Vec<View>, String> {
        self.change_then(apply, views)
    }

    /// A change whose caller does not want every table worked out again.
    pub fn record(&self, index: usize, apply: impl FnOnce(&mut Tournament) -> Result<(), Error>) -> Result<(), String> {
        self.change_then(|all| apply(all.get_mut(index).ok_or(Error::NoSuchEntry)?), |_| ())
    }

    fn change_then<T>(
        &self,
        apply: impl FnOnce(&mut Vec<Tournament>) -> Result<(), Error>,
        reply: impl FnOnce(&[Tournament]) -> T,
    ) -> Result<T, String> {
        let mut all = self.all.lock().map_err(|e| e.to_string())?;
        let mut next = all.clone();
        apply(&mut next).map_err(Error::code)?;
        self.save(&next).map_err(|e| e.to_string())?;
        let before = std::mem::replace(&mut *all, next);
        self.history.lock().map_err(|e| e.to_string())?.record(before, &all);
        Ok(reply(&all))
    }

    /// Goes one step back, or forward again.
    pub fn step(&self, redo: bool) -> Result<Vec<View>, String> {
        let mut all = self.all.lock().map_err(|e| e.to_string())?;
        let mut history = self.history.lock().map_err(|e| e.to_string())?;
        let moved = if redo { history.redo(&mut all) } else { history.undo(&mut all) };
        if moved {
            if let Err(error) = self.save(&all) {
                let _ = if redo { history.undo(&mut all) } else { history.redo(&mut all) };
                return Err(error.to_string());
            }
        }
        Ok(views(&all))
    }

    /// A registration from a phone: saved like any change, but not one that
    /// undo takes back.
    pub fn register(&self, index: usize, player: Player) -> Result<(), String> {
        let mut all = self.all.lock().map_err(|e| e.to_string())?;
        let mut next = all.clone();
        let t = next.get_mut(index).ok_or_else(|| Error::NoSuchEntry.code())?;
        let had = t.registrations.len();
        t.register(player).map_err(Error::code)?;
        self.save(&next).map_err(|e| e.to_string())?;
        *all = next;
        let t = &all[index];
        self.history.lock().map_err(|e| e.to_string())?.arrived(&t.name, &t.registrations[had..]);
        Ok(())
    }

    pub fn edit(
        &self,
        index: usize,
        apply: impl FnOnce(&mut Tournament) -> Result<(), Error>,
    ) -> Result<Vec<View>, String> {
        self.change(|all| apply(all.get_mut(index).ok_or(Error::NoSuchEntry)?))
    }

    fn save(&self, all: &[Tournament]) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temporary = self.path.with_extension("tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(all)?)?;
        fs::rename(temporary, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use op_core::System;

    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("op-store-{}-{name}", std::process::id()));
        let _ = fs::remove_file(&path);
        path
    }

    fn add(store: &Store) -> Result<Vec<View>, String> {
        store.change(|all| {
            all.push(Tournament::new("Kept", System::Swiss, 3));
            Ok(())
        })
    }

    #[test]
    fn what_was_saved_comes_back_and_a_refused_change_is_not_kept() {
        let path = scratch("keep");
        add(&Store::open(path.clone()).unwrap()).unwrap();
        let store = Store::open(path.clone()).unwrap();
        assert!(store.edit(0, |t| t.pair_next_round()).is_err());
        assert!(store.change(|all| {
            all.clear();
            Err(Error::Engine)
        })
        .is_err());
        assert_eq!(Store::open(path.clone()).unwrap().views().unwrap().len(), 1);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_damaged_file_is_refused_and_left_alone() {
        let path = scratch("damaged");
        fs::write(&path, "[{\"name\":").unwrap();
        assert!(Store::open(path.clone()).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "[{\"name\":");
        fs::remove_file(path).unwrap();
    }
}
