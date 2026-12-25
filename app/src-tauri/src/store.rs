//! All tournaments in one JSON file, rewritten after every change. Beside it,
//! the journal of steps, the snapshots and the lock that keeps a second copy of
//! the program from writing (S14).

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use op_core::shelf::{Call, Shelf};
#[cfg(test)]
use op_core::Player;
use op_core::{signup::Request, views, Error, Listed, Tournament, View};
use serde::Serialize;
use serde_json::{json, Value};

/// When the newest backup in `folder` was written, in milliseconds since 1970.
fn newest_backup(folder: &Path) -> u64 {
    let Ok(files) = fs::read_dir(folder) else { return 0 };
    files.flatten()
        .filter(|file| file.file_name().to_string_lossy().starts_with("ason-backup-"))
        .filter_map(|file| file.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|since| since.as_millis() as u64)
        .max()
        .unwrap_or(0)
}

/// How soon a write that failed is tried again.
const RETRY: Duration = Duration::from_secs(5);

struct State {
    all: Vec<Tournament>,
    shelf: Shelf,
    /// The last write failed: what is in memory is not on disk yet.
    unsaved: Option<Instant>,
    /// The file could not be read; the time of the newest snapshot.
    damaged: Option<u64>,
    backup_failed: bool,
}

pub struct Store {
    path: PathBuf,
    state: Mutex<State>,
    /// Held while this copy of the program is the one that writes.
    lock: Option<File>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub read_only: bool,
    pub unsaved: bool,
    pub damaged: Option<u64>,
    pub backup: Option<String>,
    pub backup_failed: bool,
    /// When the events were last written, by this copy or the other.
    pub saved_at: u64,
    /// When the newest backup was written; 0 when there is none.
    pub backup_at: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn parse(bytes: &[u8]) -> io::Result<Vec<Tournament>> {
    let all: Vec<Tournament> = serde_json::from_slice(bytes)?;
    if !all.iter().all(Tournament::consistent) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "inconsistent tournament file"));
    }
    Ok(all)
}

/// Written whole beside the file and then put in its place.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(temporary, path)
}

fn append(path: &Path, lines: &[String]) -> io::Result<()> {
    if lines.is_empty() {
        return Ok(());
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let mut text = lines.join("\n");
    text.push('\n');
    file.write_all(text.as_bytes())?;
    file.sync_data()
}

fn lines(path: &Path) -> Vec<String> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).lines().map(str::to_owned).collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        // Unreadable: a line no journal holds marks it so.
        Err(_) => vec!["?".to_owned()],
    }
}

impl Store {
    /// A file that exists but cannot be read is an error, never an empty list:
    /// the next save would overwrite it. Where there are snapshots to put it
    /// back from, the program opens and offers them.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let lock = OpenOptions::new().create(true).truncate(false).write(true).open(path.with_extension("lock"))?;
        let lock = lock.try_lock().is_ok().then_some(lock);
        let mut state = State { all: Vec::new(), shelf: Shelf::new(), unsaved: None, damaged: None, backup_failed: false };
        state.shelf.history.stamp.at = now();
        let read = match fs::read(&path) {
            Ok(bytes) => parse(&bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let (journal, copies) = (lines(&path.with_file_name("journal.jsonl")), lines(&path.with_file_name("snapshots.jsonl")));
        match read {
            Ok(all) => {
                state.shelf.load(&journal, &copies, &all);
                state.all = all;
            }
            Err(error) => {
                state.shelf.load(&journal, &copies, &[]);
                let (ids, newest) = state.shelf.newest();
                if ids.is_empty() {
                    return Err(error);
                }
                state.damaged = Some(newest);
            }
        }
        let store = Store { path, state: Mutex::new(state), lock };
        if store.lock.is_some() {
            let mut state = store.state().map_err(io::Error::other)?;
            let State { all, shelf, .. } = &mut *state;
            let upgraded = shelf.upgrade(all);
            let before = all.len();
            let _ = shelf.run(Call::Purge, all);
            if upgraded || before != all.len() {
                store.save(&mut state)?;
            }
        }
        Ok(store)
    }

    pub fn read_only(&self) -> bool {
        self.lock.is_none()
    }

    fn state(&self) -> Result<MutexGuard<'_, State>, String> {
        let mut state = self.state.lock().map_err(|e| e.to_string())?;
        state.shelf.history.stamp.at = now();
        // The other copy does the writing: read what it last wrote.
        if self.read_only() {
            if let Some(all) = fs::read(&self.path).ok().and_then(|b| parse(&b).ok()) {
                let journal = lines(&self.path.with_file_name("journal.jsonl"));
                state.shelf.load(&journal, &lines(&self.path.with_file_name("snapshots.jsonl")), &all);
                state.all = all;
            }
        }
        Ok(state)
    }

    /// The state, where a change may be made to it.
    fn writing(&self) -> Result<MutexGuard<'_, State>, String> {
        if self.read_only() {
            return Err("alreadyOpen".to_owned());
        }
        let state = self.state()?;
        if state.damaged.is_some() {
            return Err(Error::BadFile.code());
        }
        Ok(state)
    }

    pub fn views(&self) -> Result<Vec<View>, String> {
        Ok(views(&self.state()?.all))
    }

    pub fn all(&self) -> Result<Vec<Tournament>, String> {
        Ok(self.state()?.all.clone())
    }

    pub fn read<T>(&self, index: usize, f: impl FnOnce(&Tournament) -> T) -> Result<T, String> {
        self.state()?.all.get(index).map(f).ok_or_else(|| Error::NoSuchEntry.code())
    }

    /// Every event as it is, for a command that only looks.
    pub fn events(&self) -> Result<Vec<Tournament>, String> {
        Ok(self.state()?.all.clone())
    }

    /// Applies a change to a copy; it is kept, and answered for once on disk.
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
        let mut state = self.writing()?;
        let mut next = state.all.clone();
        apply(next.get_mut(index).ok_or_else(|| Error::NoSuchEntry.code())?).map_err(Error::code)?;
        Shelf::guard(&state.all, &next).map_err(Error::code)?;
        state.all = next;
        self.save(&mut state).map_err(|e| e.to_string())
    }

    fn change_then<T>(
        &self,
        apply: impl FnOnce(&mut Vec<Tournament>) -> Result<(), Error>,
        reply: impl FnOnce(&[Tournament]) -> T,
    ) -> Result<T, String> {
        let mut state = self.writing()?;
        let mut next = state.all.clone();
        apply(&mut next).map_err(Error::code)?;
        next.iter_mut().for_each(|t| {
            t.stamp_publications(now());
        });
        Shelf::guard(&state.all, &next).map_err(Error::code)?;
        state.shelf.number(&mut next);
        let before = std::mem::replace(&mut state.all, next);
        let State { all, shelf, .. } = &mut *state;
        shelf.changed(before, all);
        self.save(&mut state).map_err(|e| e.to_string())?;
        Ok(reply(&state.all))
    }

    /// Goes one step back, or forward again.
    pub fn step(&self, redo: bool) -> Result<Vec<View>, String> {
        let mut state = self.writing()?;
        let State { all, shelf, .. } = &mut *state;
        let moved = if redo { shelf.redo(all) } else { shelf.undo(all) };
        if moved {
            self.save(&mut state).map_err(|e| e.to_string())?;
        }
        Ok(views(&state.all))
    }

    pub fn changes(&self, index: usize) -> Result<Vec<Listed>, String> {
        let state = self.state()?;
        Ok(state.shelf.history.list(&state.all, index))
    }

    /// History, snapshots, the archive, the bin and files. `call` is as the
    /// screen wrote it; a snapshot it names is read in here.
    pub fn shelf(&self, mut call: Value) -> Result<Value, String> {
        for name in ["preview_snapshot", "restore"] {
            if let Some(args) = call.get_mut(name) {
                let id = args["id"].as_str().unwrap_or_default();
                if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                    return Err(Error::BadFile.code());
                }
                let data = fs::read_to_string(self.snapshot(id)).map_err(|_| Error::BadFile.code())?;
                args["data"] = json!(data);
            }
        }
        let call: Call = serde_json::from_value(call).map_err(|e| e.to_string())?;
        if call.is_read() {
            let mut state = self.state()?;
            let State { all, shelf, .. } = &mut *state;
            return shelf.run(call, all).map_err(Error::code);
        }
        let mut state = self.writing()?;
        let State { all, shelf, .. } = &mut *state;
        let answer = shelf.run(call, all).map_err(Error::code)?;
        self.save(&mut state).map_err(|e| e.to_string())?;
        Ok(answer)
    }

    /// Puts every event back from its newest snapshot, keeping the damaged file.
    pub fn recover(&self) -> Result<Vec<View>, String> {
        if self.read_only() {
            return Err("alreadyOpen".to_owned());
        }
        let mut state = self.state()?;
        let all: Vec<Tournament> = state
            .shelf
            .newest()
            .0
            .iter()
            .filter_map(|id| fs::read_to_string(self.snapshot(id)).ok())
            .filter_map(|data| Tournament::from_json(&data).ok())
            .collect();
        if all.is_empty() {
            return Err(Error::BadFile.code());
        }
        fs::copy(&self.path, self.path.with_extension("damaged")).map_err(|e| e.to_string())?;
        state.all = all;
        state.damaged = None;
        self.save(&mut state).map_err(|e| e.to_string())?;
        Ok(views(&state.all))
    }

    /// What a phone sent: saved at once, and a step to undo only when the
    /// closure says it changed a result.
    pub fn take<T>(&self, index: usize, apply: impl FnOnce(&mut Tournament) -> (T, bool)) -> Result<T, String> {
        let mut state = self.writing()?;
        let mut next = state.all.clone();
        let (answer, step) = apply(next.get_mut(index).ok_or_else(|| Error::NoSuchEntry.code())?);
        if step {
            next[index].stamp_publications(now());
        }
        Shelf::guard(&state.all, &next).map_err(Error::code)?;
        let before = std::mem::replace(&mut state.all, next);
        let State { all, shelf, .. } = &mut *state;
        if step {
            shelf.number(all);
            shelf.changed(before, all);
        }
        self.save(&mut state).map_err(|e| e.to_string())?;
        Ok(answer)
    }

    /// A request from the registration page. What it changes is saved like any
    /// change, but undo does not take it back.
    pub fn public(&self, index: usize, request: Request, now: &str, seed: &str) -> Result<Value, String> {
        if !request.writes() {
            return self.read(index, |t| t.clone().answer(request, now, seed).map_err(Error::code))?;
        }
        let mut state = self.writing()?;
        let mut next = state.all.clone();
        let t = next.get_mut(index).ok_or_else(|| Error::NoSuchEntry.code())?;
        let had = t.registrations.len();
        let answer = t.answer(request, now, seed).map_err(Error::code)?;
        Shelf::guard(&state.all, &next).map_err(Error::code)?;
        state.all = next;
        let State { all, shelf, .. } = &mut *state;
        shelf.history.arrived(&all[index].name, all[index].registrations.get(had..).unwrap_or_default());
        self.save(&mut state).map_err(|e| e.to_string())?;
        Ok(answer)
    }

    pub fn edit(
        &self,
        index: usize,
        apply: impl FnOnce(&mut Tournament) -> Result<(), Error>,
    ) -> Result<Vec<View>, String> {
        self.change(|all| apply(all.get_mut(index).ok_or(Error::NoSuchEntry)?))
    }

    fn snapshot(&self, id: &str) -> PathBuf {
        self.path.with_file_name("snapshots").join(format!("{id}.json"))
    }

    /// The journal first, then the events: a step whose result never arrived is
    /// seen and stepped back over when the file is next opened.
    fn write(&self, state: &mut State) -> io::Result<()> {
        let mut out = state.shelf.take_out();
        let logs = [self.path.with_file_name("journal.jsonl"), self.path.with_file_name("snapshots.jsonl"), self.path.with_file_name("log.jsonl")];
        let lengths = logs.each_ref().map(|log| fs::metadata(log).map_or(0, |m| m.len()));
        let done = (|| {
            if !out.blobs.is_empty() {
                fs::create_dir_all(self.path.with_file_name("snapshots"))?;
            }
            for (id, data) in &out.blobs {
                let path = self.snapshot(id);
                replace(&path, data.as_bytes())?;
                if fs::read(&path)? != data.as_bytes() {
                    replace(&path, data.as_bytes())?;
                }
            }
            append(&logs[0], &out.lines)?;
            append(&logs[1], &out.copies)?;
            // The operation log (S31) is also kept on its own, only ever added to.
            let ops: Vec<String> = out.lines.iter().filter(|l| l.starts_with(r#"{"j":"op""#)).cloned().collect();
            append(&logs[2], &ops)?;
            replace(&self.path, &serde_json::to_vec_pretty(&state.all)?)
        })();
        match done {
            Ok(()) => {
                for id in out.dropped.drain(..) {
                    let _ = fs::remove_file(self.snapshot(&id));
                }
                if !out.blobs.is_empty() {
                    self.back_up(state);
                }
                Ok(())
            }
            Err(error) => {
                for (log, length) in logs.iter().zip(lengths) {
                    let _ = OpenOptions::new().write(true).open(log).and_then(|f| f.set_len(length));
                }
                state.shelf.put_back(out);
                Err(error)
            }
        }
    }

    fn save(&self, state: &mut State) -> io::Result<()> {
        let done = self.write(state);
        state.unsaved = done.is_err().then(Instant::now);
        done
    }

    /// The second copy, where one is asked for. That it cannot be made is told,
    /// and stands in nobody's way.
    fn back_up(&self, state: &mut State) {
        let Some(folder) = self.backup() else { return };
        let copy = || -> io::Result<()> {
            let text = serde_json::to_vec_pretty(&state.all)?;
            replace(&Path::new(&folder).join(format!("ason-backup-{}.json", state.shelf.history.stamp.at)), &text)
        };
        state.backup_failed = copy().is_err();
    }

    pub fn backup(&self) -> Option<String> {
        fs::read_to_string(self.path.with_file_name("backup.txt")).ok().filter(|f| !f.is_empty())
    }

    pub fn set_backup(&self, folder: Option<String>) -> Result<(), String> {
        let mut state = self.writing()?;
        state.backup_failed = false;
        fs::write(self.path.with_file_name("backup.txt"), folder.unwrap_or_default()).map_err(|e| e.to_string())
    }

    /// Tries a failed write again once it has waited long enough.
    pub fn retry(&self) {
        let Ok(mut state) = self.state() else { return };
        if state.unsaved.is_some_and(|at| at.elapsed() >= RETRY) {
            let _ = self.save(&mut state);
        }
    }

    pub fn status(&self) -> Result<Status, String> {
        let state = self.state()?;
        let saved_at = fs::metadata(&self.path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as u64);
        Ok(Status {
            read_only: self.read_only(),
            unsaved: state.unsaved.is_some(),
            damaged: state.damaged,
            backup: self.backup(),
            backup_failed: state.backup_failed,
            saved_at,
            backup_at: self.backup().map_or(0, |folder| newest_backup(Path::new(&folder))),
        })
    }

    /// Asks the copy that writes to come to the front.
    pub fn ask_for_focus(&self) -> Result<(), String> {
        fs::write(self.path.with_file_name("focus"), "").map_err(|e| e.to_string())
    }

    /// Whether another copy has asked; asked once.
    pub fn focus_asked(&self) -> bool {
        !self.read_only() && fs::remove_file(self.path.with_file_name("focus")).is_ok()
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
