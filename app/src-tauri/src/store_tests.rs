use super::*;
use op_core::{GameResult, System};

fn scratch(name: &str) -> PathBuf {
    folder(name).join("tournaments.json")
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
    assert_eq!(result(&again), Some(GameResult::WhiteWins));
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

fn result(store: &Store) -> Option<GameResult> {
    store.read(0, |t| t.rounds[0].boards[0].result).unwrap()
}

/// A store in a folder of its own, with one paired event.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("op-s14-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn enter(store: &Store, r: GameResult) -> Result<(), String> {
    store.record(0, |t| t.set_result(0, 0, Some(r)))
}

#[test]
fn t_c_36_steps_outlast_the_program() {
    let path = folder("c36").join("tournaments.json");
    let store = big_event(&path, 8);
    for board in 0..3 {
        store.record(0, |t| t.set_result(0, board, Some(GameResult::Draw))).unwrap();
    }
    drop(store);
    let store = Store::open(path.clone()).unwrap();
    let entered = |s: &Store| s.read(0, |t| t.rounds[0].boards.iter().filter(|b| b.result.is_some()).count()).unwrap();
    for left in [2, 1, 0] {
        store.step(false).unwrap();
        assert_eq!(entered(&store), left);
    }
    for back in [1, 2, 3] {
        store.step(true).unwrap();
        assert_eq!(entered(&store), back);
    }
}

#[test]
fn t_c_01_a_second_copy_only_reads_and_a_killed_one_locks_nothing() {
    let path = folder("c01").join("tournaments.json");
    let first = big_event(&path, 4);
    let second = Store::open(path.clone()).unwrap();
    assert!(second.read_only() && !first.read_only());
    enter(&first, GameResult::Draw).unwrap();
    assert_eq!(result(&second), Some(GameResult::Draw));
    assert_eq!(enter(&second, GameResult::WhiteWins), Err("alreadyOpen".to_owned()));
    assert_eq!(result(&first), Some(GameResult::Draw));
    second.ask_for_focus().unwrap();
    assert!(first.focus_asked() && !first.focus_asked());
    drop(first);
    let again = Store::open(path).unwrap();
    assert!(!again.read_only());
    enter(&again, GameResult::BlackWins).unwrap();
}

#[test]
fn t05_a_backup_folder_that_is_gone_does_not_stop_saving() {
    let dir = folder("t05");
    let path = dir.join("tournaments.json");
    let store = big_event(&path, 4);
    let usb = dir.join("usb");
    fs::create_dir(&usb).unwrap();
    store.set_backup(Some(usb.to_string_lossy().into_owned())).unwrap();
    fs::remove_dir_all(&usb).unwrap();
    enter(&store, GameResult::Draw).unwrap();
    store.shelf(serde_json::json!({ "snapshot": { "index": 0 } })).unwrap();
    assert!(store.status().unwrap().backup_failed);
    drop(store);
    assert_eq!(result(&Store::open(path).unwrap()), Some(GameResult::Draw));
}

#[test]
fn t_c_02_pairing_and_finishing_a_round_each_make_a_copy() {
    let dir = folder("c02");
    let path = dir.join("tournaments.json");
    let store = Store::open(path).unwrap();
    store
        .change(|all| {
            all.push(Tournament::new("Kept", System::Swiss, 3));
            all[0].add_players(vec![Player::named("Ana Test", None), Player::named("Bo Test", None)])
        })
        .unwrap();
    let usb = dir.join("usb");
    fs::create_dir(&usb).unwrap();
    store.set_backup(Some(usb.to_string_lossy().into_owned())).unwrap();
    let copies = || fs::read_dir(&usb).unwrap().count();
    assert_eq!(store.status().unwrap().backup_at, 0);
    std::thread::sleep(std::time::Duration::from_millis(5));
    store.edit(0, |t| t.pair_next_round()).unwrap();
    assert_eq!(copies(), 1);
    std::thread::sleep(std::time::Duration::from_millis(5));
    enter(&store, GameResult::Draw).unwrap();
    assert_eq!(copies(), 2);
    // S06-N05 asks how old the newest one is.
    assert!(store.status().unwrap().backup_at > 1_700_000_000_000);
}

#[test]
fn s14_e01_a_write_that_failed_is_tried_again_after_five_seconds() {
    let path = folder("e01").join("tournaments.json");
    let store = big_event(&path, 4);
    let temporary = path.with_extension("tmp");
    fs::create_dir(&temporary).unwrap();
    assert!(enter(&store, GameResult::Draw).is_err());
    assert!(store.status().unwrap().unsaved);
    fs::remove_dir(&temporary).unwrap();
    store.retry();
    assert!(store.status().unwrap().unsaved, "not before five seconds");
    std::thread::sleep(std::time::Duration::from_millis(5100));
    store.retry();
    assert!(!store.status().unwrap().unsaved);
    drop(store);
    assert_eq!(result(&Store::open(path).unwrap()), Some(GameResult::Draw));
}

#[test]
fn s14_e02_a_cut_off_file_is_put_back_from_the_newest_snapshot() {
    let path = folder("e02").join("tournaments.json");
    let store = big_event(&path, 4);
    enter(&store, GameResult::Draw).unwrap();
    store.shelf(serde_json::json!({ "snapshot": { "index": 0 } })).unwrap();
    let good = store.read(0, Clone::clone).unwrap();
    drop(store);
    let bytes = fs::read(&path).unwrap();
    fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
    let store = Store::open(path.clone()).unwrap();
    assert!(store.status().unwrap().damaged.is_some());
    assert!(store.views().unwrap().is_empty());
    assert!(enter(&store, GameResult::WhiteWins).is_err());
    store.recover().unwrap();
    assert_eq!(store.read(0, Clone::clone).unwrap(), good);
    assert_eq!(fs::read(path.with_extension("damaged")).unwrap(), bytes[..bytes.len() / 2]);
}
