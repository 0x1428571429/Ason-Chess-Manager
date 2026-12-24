//! All tournaments in one JSON file, rewritten after every change.

use std::{fs, io, path::PathBuf, sync::Mutex};

use op_core::{views, Error, History, Player, Published, Tournament, View, Listed};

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

    /// Saved like any change, but not one that undo takes back.
    pub fn mark(&self, index: usize, apply: impl FnOnce(&mut Tournament) -> Result<(), Error>) -> Result<(), String> {
        let mut all = self.all.lock().map_err(|e| e.to_string())?;
        let mut next = all.clone();
        apply(next.get_mut(index).ok_or_else(|| Error::NoSuchEntry.code())?).map_err(Error::code)?;
        self.save(&next).map_err(|e| e.to_string())?;
        *all = next;
        Ok(())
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

    pub fn changes(&self, index: usize) -> Result<Vec<Listed>, String> {
        let all = self.all.lock().map_err(|e| e.to_string())?;
        Ok(self.history.lock().map_err(|e| e.to_string())?.list(&all, index))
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

    /// Where the tournament published under this id is now.
    pub fn published(&self, id: &str) -> Option<usize> {
        let all = self.all.lock().ok()?;
        all.iter().position(|t| t.publication.as_ref().is_some_and(|p| p.id == id))
    }

    /// Lets `prepare` look at every tournament, and keeps the record it gives
    /// back for one of them. Undo does not take that back.
    pub fn publish<T>(
        &self,
        index: usize,
        prepare: impl FnOnce(&[Tournament]) -> Result<(T, Option<Published>), String>,
    ) -> Result<T, String> {
        let mut all = self.all.lock().map_err(|e| e.to_string())?;
        if index >= all.len() {
            return Err(Error::NoSuchEntry.code());
        }
        let (made, record) = prepare(&all)?;
        if record.is_some() {
            let before = std::mem::replace(&mut all[index].publication, record);
            if let Err(error) = self.save(&all) {
                all[index].publication = before;
                return Err(error.to_string());
            }
        }
        Ok(made)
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
    use op_core::{GameResult, System};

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

    /// S01-E09: what could not be written is not taken as stored; written
    /// again, it is there when the file is opened.
    #[test]
    fn s01_e09_a_result_that_cannot_be_written_is_written_when_tried_again() {
        let path = scratch("e09");
        let store = big_event(&path, 4);
        let temporary = path.with_extension("tmp");
        // The file cannot be written while a folder stands where it goes first.
        fs::create_dir(&temporary).unwrap();
        let one = |t: &mut Tournament| t.set_result(0, 0, Some(GameResult::WhiteWins));
        assert!(store.record(0, one).is_err());
        fs::remove_dir(&temporary).unwrap();
        store.record(0, one).unwrap();
        let again = Store::open(path.clone()).unwrap();
        assert_eq!(again.all.lock().unwrap()[0].rounds[0].boards[0].result, Some(GameResult::WhiteWins));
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

    fn big_event(path: &PathBuf, players: u32) -> Store {
        let store = Store::open(path.clone()).unwrap();
        store
            .change(|all| {
                let mut t = Tournament::new("Big", System::Swiss, 9);
                t.add_players((0..players).map(|i| Player::named(&format!("P{i:05}"), Some(2800 - i / 2))).collect())?;
                t.pair_next_round()?;
                all.push(t);
                Ok(())
            })
            .unwrap();
        store
    }

    /// S01 T22: a key held down over 1000 boards. Nothing is lost, and each
    /// result is on disk within 50 ms. Timed, so it runs on its own in release.
    #[test]
    #[ignore = "performance: run with --release -- --ignored"]
    fn s01_t22_every_key_of_a_2000_player_round_is_saved_within_50_ms() {
        let path = scratch("t22");
        let store = big_event(&path, 2000);
        let mut slowest = std::time::Duration::ZERO;
        for board in 0..1000 {
            let started = std::time::Instant::now();
            store.record(0, |t| t.set_result(0, board, Some(GameResult::WhiteWins))).unwrap();
            slowest = slowest.max(started.elapsed());
        }
        let reopened = Store::open(path.clone()).unwrap();
        let kept = reopened.read(0, |t| t.rounds[0].boards.iter().filter(|b| b.result == Some(GameResult::WhiteWins)).count()).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(kept, 1000);
        println!("slowest save: {slowest:?}");
        assert!(slowest.as_millis() <= 50, "{slowest:?}");
    }

    /// The process that S01 T23 kills; does nothing when run by itself.
    #[test]
    fn s01_t23_child_records_and_waits() {
        let Some(path) = std::env::var_os("OP_KILLED_STORE") else { return };
        let store = Store::open(path.into()).unwrap();
        store.record(0, |t| t.set_result(0, 0, Some(GameResult::BlackWins))).unwrap();
        println!("recorded");
        std::thread::sleep(std::time::Duration::from_secs(600));
    }

    /// S01 T23: killed a second after a result, the program opens with it.
    #[test]
    fn s01_t23_a_result_survives_the_process_being_killed() {
        use std::io::BufRead;
        let path = scratch("t23");
        drop(big_event(&path, 10));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["s01_t23_child_records_and_waits", "--nocapture", "--test-threads=1"])
            .env("OP_KILLED_STORE", &path)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let recorded = io::BufReader::new(child.stdout.take().unwrap()).lines().any(|line| line.unwrap().ends_with("recorded"));
        std::thread::sleep(std::time::Duration::from_secs(1));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(recorded);
        let result = Store::open(path.clone()).unwrap().read(0, |t| t.rounds[0].boards[0].result).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(result, Some(GameResult::BlackWins));
    }

    #[test]
    fn s01_t35_a_check_is_on_disk_and_undo_passes_it_by() {
        let path = scratch("checks");
        let store = Store::open(path.clone()).unwrap();
        add(&store).unwrap();
        store
            .edit(0, |t| {
                t.add_text("Ann\nBen")?;
                t.pair_next_round()
            })
            .unwrap();
        // The result alone is the step that is taken back.
        store.edit(0, |t| t.set_result(0, 0, Some(GameResult::Draw))).unwrap();
        store.mark(0, |t| t.verify_result(0, 0, true)).unwrap();
        let again = Store::open(path).unwrap();
        assert_eq!(again.read(0, |t| t.rounds[0].boards[0].verified).unwrap(), Some(true));
        // One step back is the result itself, not the check.
        store.step(false).unwrap();
        assert_eq!(store.read(0, |t| t.rounds[0].boards[0].result).unwrap(), None);
    }
}
