#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod download;
mod pgn;
mod printing;
mod qr;
mod share;
mod ratings;
mod store;

use std::{fs, path::Path};

use op_core::{Detail, Ranking, Scoring, Standing, Card, Form, View, ByeRules, ByeType, Repair, Check, Error, GameResult, Info, Player, System, TieBreakSpec, Tournament};
use op_core::adjust::{Consent, Difference, Op, TagRule, Verdict};
use op_core::trf::{self, Points};
use op_core::{file_name, TrfCheck};
use store::Store;
use op_core::reports::{Format, Output, Request};
use op_core::checks::{Finding, Known};
use op_core::numbers::{Late, Numbering};
use op_core::stats::{PlayerCard, Statistics};
use op_core::prizes::PrizeTable;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};

type Reply = Result<Vec<View>, String>;

// Every command is async so that pairing a large field never freezes a window.

#[tauri::command(async)]
fn list(store: State<Store>) -> Reply {
    store.views()
}

#[tauri::command(async)]
fn changes(store: State<Store>, index: usize) -> Result<Vec<op_core::Listed>, String> {
    store.changes(index)
}

#[tauri::command(async)]
fn undo(app: tauri::AppHandle, store: State<Store>) -> Reply {
    step(app, store, false)
}

#[tauri::command(async)]
fn redo(app: tauri::AppHandle, store: State<Store>) -> Reply {
    step(app, store, true)
}

/// A step can bring back or take away a tournament, so what points at one by
/// its place is closed, as on deletion.
fn step(app: tauri::AppHandle, store: State<Store>, redo: bool) -> Reply {
    let before = store.views()?.len();
    let after = store.step(redo)?;
    if after.len() != before {
        set_sharing(app.clone(), None, false)?;
        if let Some(window) = app.get_webview_window("screen") {
            window.close().map_err(|e| e.to_string())?;
        }
    }
    Ok(after)
}

#[tauri::command(async)]
fn create(store: State<Store>, name: String, system: System, rounds: u32) -> Reply {
    store.change(|all| {
        if name.trim().is_empty() {
            return Err(Error::EmptyName);
        }
        all.push(Tournament::new(&name, system, rounds));
        Ok(())
    })
}

/// Opens a TRF report or a file this program saved.
#[tauri::command(async)]
fn import_tournament(store: State<Store>, text: String) -> Reply {
    store.change(|all| {
        let json = text.trim_start_matches('\u{feff}').trim_start().starts_with('{');
        all.push(if json { Tournament::from_json(&text)? } else { Tournament::from_trf(&text)? });
        Ok(())
    })
}

#[tauri::command(async)]
fn preview_trf(text: String, points: Option<Points>) -> serde_json::Value {
    match trf::preview(&text, points) {
        Ok(preview) => serde_json::json!({ "preview": preview }),
        Err(error) => serde_json::json!({ "error": error }),
    }
}

#[tauri::command(async)]
fn import_trf(store: State<Store>, text: String, points: Option<Points>) -> Reply {
    store.change(|all| {
        all.push(trf::read(&text, points).map_err(|_| Error::BadFile)?.tournament);
        Ok(())
    })
}

#[tauri::command(async)]
fn import_trf_players(store: State<Store>, index: usize, text: String) -> Reply {
    store.edit(index, |t| t.add_trf_players(&text))
}

#[tauri::command(async)]
fn trf_check(store: State<Store>, index: usize) -> Result<TrfCheck, String> {
    store.read(index, |t| t.trf_check())
}

#[tauri::command(async)]
fn engine_says(store: State<Store>, index: usize) -> Result<String, String> {
    store.read(index, |t| t.engine_says())
}

#[tauri::command(async)]
fn generate_latin(store: State<Store>, index: usize) -> Reply {
    store.edit(index, |t| {
        t.generate_latin();
        Ok(())
    })
}

#[tauri::command(async)]
fn rename_tournament(store: State<Store>, index: usize, name: String) -> Reply {
    store.edit(index, |t| t.rename(&name))
}

#[tauri::command(async)]
fn set_cancelled(store: State<Store>, index: usize, cancelled: bool) -> Reply {
    store.edit(index, |t| {
        t.cancelled = cancelled;
        Ok(())
    })
}

/// The others move up a place, so whatever points at one by its place is closed.
#[tauri::command(async)]
fn delete_tournament(app: tauri::AppHandle, store: State<Store>, index: usize) -> Reply {
    set_sharing(app.clone(), None, false)?;
    if let Some(window) = app.get_webview_window("screen") {
        window.close().map_err(|e| e.to_string())?;
    }
    store.change(|all| {
        if index >= all.len() {
            return Err(Error::NoSuchEntry);
        }
        all.remove(index);
        Ok(())
    })
}

#[tauri::command(async)]
fn split_tournament(app: tauri::AppHandle, store: State<Store>, index: usize, by: op_core::SplitBy, size: u32) -> Reply {
    // The places in the list move, as they do on a delete.
    set_sharing(app.clone(), None, false)?;
    if let Some(window) = app.get_webview_window("screen") {
        window.close().map_err(|e| e.to_string())?;
    }
    store.change(|all| op_core::split(all, index, by, size))
}

#[tauri::command(async)]
fn add_players(store: State<Store>, index: usize, text: String, late: Option<Late>, at: Option<String>) -> Reply {
    store.edit(index, |t| t.add_text_late(&text, late.unwrap_or_default(), &at.unwrap_or_default()))
}

#[tauri::command(async)]
fn check_in(store: State<Store>, index: usize, numbers: Vec<u32>, present: bool) -> Reply {
    store.edit(index, |t| t.check_in(&numbers, present))
}

#[tauri::command]
fn entered_names(text: String) -> Vec<String> {
    op_core::numbers::entered_names(&text)
}

#[tauri::command(async)]
fn set_numbering(store: State<Store>, index: usize, rules: Numbering) -> Reply {
    store.edit(index, |t| t.set_numbering(rules))
}

#[tauri::command(async)]
fn number_changes(store: State<Store>, index: usize, rules: Numbering, keep: bool) -> Result<Vec<(u32, u32)>, String> {
    store.read(index, |t| t.number_changes(&rules, keep))
}

#[tauri::command(async)]
fn sort_numbers(store: State<Store>, index: usize, rules: Numbering, keep: bool, reason: String, at: String) -> Reply {
    store.edit(index, |t| t.sort_numbers(rules, keep, &reason, &at))
}

#[tauri::command(async)]
fn move_number(store: State<Store>, index: usize, number: u32, to: u32, reason: String, at: String) -> Reply {
    store.edit(index, |t| t.move_number(number, to, &reason, &at))
}

#[tauri::command(async)]
fn update_player(store: State<Store>, index: usize, number: u32, player: Player) -> Reply {
    store.edit(index, |t| t.update_player(number, player))
}

#[tauri::command(async)]
fn remove_player(store: State<Store>, index: usize, number: u32) -> Reply {
    store.edit(index, |t| t.remove_player(number))
}

#[tauri::command(async)]
fn set_options(
    store: State<Store>,
    index: usize,
    info: Info,
    rounds: u32,
    cycles: u32,
    protect_club: bool,
    accelerated: bool,
    tie_breaks: Vec<TieBreakSpec>,
    rate_special: bool,
) -> Reply {
    store.edit(index, |t| {
        t.set_options(info, rounds, cycles, protect_club, accelerated, tie_breaks, rate_special);
        Ok(())
    })
}

#[tauri::command(async)]
fn set_ranking(store: State<Store>, index: usize, scoring: Scoring, ranking: Ranking) -> Reply {
    store.edit(index, |t| {
        (t.scoring, t.ranking) = (scoring, ranking);
        Ok(())
    })
}

#[tauri::command(async)]
fn draw_lots(store: State<Store>, index: usize, at: u64, seed: u64) -> Reply {
    store.edit(index, |t| {
        t.draw_lots(at, seed);
        Ok(())
    })
}

#[tauri::command(async)]
fn undo_lots(store: State<Store>, index: usize) -> Reply {
    store.edit(index, |t| {
        t.undo_lots();
        Ok(())
    })
}

#[tauri::command(async)]
fn standings_after(store: State<Store>, index: usize, rounds: u32) -> Result<Vec<Standing>, String> {
    store.read(index, |t| t.standings_after(rounds))
}

#[tauri::command(async)]
fn explain(store: State<Store>, index: usize, number: u32, tie: usize, rounds: u32) -> Result<Vec<Detail>, String> {
    store.read(index, |t| t.explain(number, tie, rounds))
}

#[tauri::command(async)]
fn player_card(store: State<Store>, index: usize, number: u32, rounds: u32) -> Result<PlayerCard, String> {
    store.read(index, |t| t.player_card(number, rounds))
}

#[tauri::command(async)]
fn statistics(store: State<Store>, index: usize, rounds: u32, today: String) -> Result<Statistics, String> {
    store.read(index, |t| t.statistics(rounds, &today))
}

// Not async: saves must land in the order they were made.
#[tauri::command]
fn set_form(store: State<Store>, index: usize, form: Form, card: Card) -> Reply {
    store.edit(index, |t| {
        t.set_form(form, card);
        Ok(())
    })
}

#[tauri::command(async)]
fn mark_paid(store: State<Store>, index: usize, text: String) -> Reply {
    store.edit(index, |t| {
        t.mark_paid(&text);
        Ok(())
    })
}

#[tauri::command(async)]
fn checks(store: State<Store>, index: usize, known: Known) -> Result<Vec<Finding>, String> {
    store.read(index, |t| t.checks(&known))
}

#[tauri::command(async)]
fn pair(store: State<Store>, index: usize, ignored: Option<Vec<String>>, at: Option<String>) -> Reply {
    store.edit(index, |t| t.pair_past(&ignored.unwrap_or_default(), &at.unwrap_or_default()))
}

#[tauri::command(async)]
fn pair_by_hand(store: State<Store>, index: usize, boards: Vec<(u32, u32)>, byes: Vec<(u32, ByeType)>) -> Reply {
    store.edit(index, |t| t.pair_by_hand(&boards, &byes))
}

#[tauri::command(async)]
fn delete_last_round(store: State<Store>, index: usize) -> Reply {
    store.edit(index, |t| {
        t.delete_last_round();
        Ok(())
    })
}

#[tauri::command(async)]
fn pair_again(store: State<Store>, index: usize) -> Reply {
    store.edit(index, |t| t.pair_again())
}

#[tauri::command(async)]
fn set_result(store: State<Store>, index: usize, round: usize, board: usize, result: Option<GameResult>) -> Reply {
    store.edit(index, |t| t.set_result(round, board, result))
}

#[tauri::command(async)]
fn record_result(store: State<Store>, index: usize, round: usize, board: usize, result: Option<GameResult>) -> Result<(), String> {
    store.record(index, |t| t.set_result(round, board, result))
}

#[tauri::command(async)]
fn swap_colors(store: State<Store>, index: usize, round: usize, board: usize) -> Reply {
    store.edit(index, |t| t.swap_colors(round, board))
}

#[tauri::command(async)]
fn flip_colors(store: State<Store>, index: usize, round: usize, board: usize) -> Reply {
    store.edit(index, |t| t.flip_colors(round, board))
}

#[tauri::command(async)]
fn set_absences(store: State<Store>, index: usize, number: u32, changes: Vec<(u32, Option<ByeType>)>, note: String, overrule: bool) -> Reply {
    store.edit(index, |t| t.set_absences(number, &changes, &note, overrule))
}

#[tauri::command(async)]
fn withdraw(store: State<Store>, index: usize, number: u32, from: u32, counts: bool) -> Reply {
    store.edit(index, |t| t.withdraw(number, from, counts))
}

#[tauri::command(async)]
fn reinstate(store: State<Store>, index: usize, number: u32) -> Reply {
    store.edit(index, |t| t.reinstate(number))
}

#[tauri::command(async)]
fn leave_paired_round(store: State<Store>, index: usize, number: u32, kind: ByeType, withdraw: bool, repair: Repair, overrule: bool) -> Reply {
    store.edit(index, |t| t.leave_paired_round(number, kind, withdraw, repair, overrule))
}

#[tauri::command(async)]
fn set_bye_rules(store: State<Store>, index: usize, rules: ByeRules) -> Reply {
    store.edit(index, |t| t.set_bye_rules(rules))
}

#[tauri::command(async)]
fn verify_result(store: State<Store>, index: usize, round: usize, board: usize, matched: bool) -> Result<(), String> {
    store.mark(index, |t| t.verify_result(round, board, matched))
}

#[tauri::command(async)]
fn correct_result(store: State<Store>, index: usize, round: usize, board: usize, result: GameResult) -> Reply {
    store.edit(index, |t| t.correct_result(round, board, result))
}

#[tauri::command(async)]
fn swap_players(store: State<Store>, index: usize, a: u32, b: u32) -> Reply {
    store.edit(index, |t| t.swap_players(a, b))
}

#[tauri::command(async)]
fn set_prize_table(store: State<Store>, index: usize, table: PrizeTable, excluded: Vec<u32>) -> Reply {
    store.edit(index, |t| {
        t.set_prizes(table, &excluded);
        Ok(())
    })
}

#[tauri::command(async)]
fn adjust(store: State<Store>, index: usize, round: u32, op: Op, consent: Consent) -> Reply {
    store.edit(index, |t| t.adjust(round, &op, &consent))
}

#[tauri::command(async)]
fn check_adjust(store: State<Store>, index: usize, round: u32, op: Op) -> Result<Verdict, String> {
    store.read(index, |t| t.check_adjust(round, &op))?.map_err(|e| e.code())
}

#[tauri::command(async)]
fn repair_round(store: State<Store>, index: usize, round: u32, keep_presets: bool, discard_results: bool, at: String) -> Reply {
    store.edit(index, |t| t.repair_round(round, keep_presets, discard_results, &at))
}

#[tauri::command(async)]
fn swap_rounds(store: State<Store>, index: usize, a: u32, b: u32, at: String) -> Reply {
    store.edit(index, |t| t.swap_rounds(a, b, &at))
}

#[tauri::command(async)]
fn verify_round(store: State<Store>, index: usize, round: u32) -> Result<Vec<Difference>, String> {
    store.read(index, |t| t.verify_round(round))?.map_err(|e| e.code())
}

#[tauri::command(async)]
fn set_pairing_desk(store: State<Store>, index: usize, casual: bool, forbidden: Vec<[u32; 2]>, avoid_tags: bool, tag_rules: Vec<TagRule>, club_rounds: u32) -> Reply {
    store.edit(index, |t| t.set_pairing_desk(casual, forbidden, avoid_tags, tag_rules, club_rounds))
}

#[tauri::command(async)]
fn publish_round(store: State<Store>, index: usize, round: u32) -> Reply {
    store.edit(index, |t| t.publish_round(round))
}

/// A list as pages, text, CSV or a spreadsheet.
#[tauri::command(async)]
fn report(store: State<Store>, index: usize, request: Request, format: Format) -> Result<Output, String> {
    store.read(index, |t| t.report(&request, format))
}

/// A list or a print template saved as a file.
#[tauri::command(async)]
fn save_file(app: tauri::AppHandle, name: String, extension: String, bytes: Vec<u8>) -> Result<String, String> {
    let extension = match extension.as_str() {
        "html" | "txt" | "csv" | "xlsx" => extension,
        _ => "print.json".to_owned(),
    };
    download(&app, &name, &extension, &bytes)
}

/// Writes into the Downloads folder without replacing anything, and says where.
#[tauri::command(async)]
fn export(app: tauri::AppHandle, store: State<Store>, index: usize, kind: String) -> Result<String, String> {
    let (name, made) = store.read(index, |t| (t.name.clone(), t.export(&kind)))?;
    let (text, extension) = made.map_err(Error::code)?;
    download(&app, &name, extension, text.as_bytes())
}

/// An invitation card as a picture, a card template to work on, or a
/// tournament template to pass on.
#[tauri::command(async)]
fn save_card(app: tauri::AppHandle, name: String, extension: String, bytes: Vec<u8>) -> Result<String, String> {
    let extension = match extension.as_str() {
        "png" => "card.png",
        "svg" => "card.svg",
        _ => "template.json",
    };
    download(&app, &name, extension, &bytes)
}

fn download(app: &tauri::AppHandle, name: &str, extension: &str, bytes: &[u8]) -> Result<String, String> {
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    // Endings such as "_TRF16.txt" follow the name without a dot.
    let path = (1..1000)
        .map(|n| dir.join(file_name(&if n == 1 { safe.clone() } else { format!("{safe} {n}") }, extension)))
        .find(|p| !Path::exists(p))
        .ok_or_else(|| "file".to_owned())?;
    fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command(async)]
fn bench_absent(store: State<Store>, index: usize) -> Reply {
    store.edit(index, |t| t.bench_absent())
}

#[tauri::command(async)]
fn checklist(store: State<Store>, index: usize) -> Result<Vec<Check>, String> {
    store.read(index, |t| t.checklist())
}

/// Switches sharing on the local network on for one tournament, or off.
/// Returns the address while it is on.
#[tauri::command(async)]
fn set_sharing(app: tauri::AppHandle, index: Option<usize>, registration: bool) -> Result<Option<String>, String> {
    let sharing = app.state::<share::Sharing>();
    let mut server = sharing.0.lock().map_err(|e| e.to_string())?;
    *server = None;
    if let Some(index) = index {
        let handle = app.clone();
        let source = move || handle.state::<Store>().read(index, |t| t.published().to_string()).ok();
        let registration = registration.then(|| {
            let handle = app.clone();
            let take = move |player| handle.state::<Store>().register(index, player);
            let handle = app.clone();
            let form = move || handle.state::<Store>().read(index, |t| share::form(t).to_string()).ok();
            share::Registration { take: Box::new(take), form: Box::new(form) }
        });
        let started = share::Server::start(std::sync::Arc::new(source), registration.map(std::sync::Arc::new)).map_err(|e| e.to_string())?;
        *server = Some((index, started));
    }
    Ok(server.as_ref().map(|(_, s)| s.url.clone()))
}

#[tauri::command(async)]
fn decide_registration(store: State<Store>, index: usize, place: usize, accept: bool) -> Reply {
    store.edit(index, |t| t.decide_registration(place, accept))
}

/// The address a tournament is shared at, if it is.
#[tauri::command(async)]
fn sharing(app: tauri::AppHandle, index: usize) -> Result<Option<String>, String> {
    let sharing = app.state::<share::Sharing>();
    let server = sharing.0.lock().map_err(|e| e.to_string())?;
    Ok(server.as_ref().filter(|(shared, _)| *shared == index).map(|(_, s)| s.url.clone()))
}

#[tauri::command(async)]
fn qr_code(text: String) -> Result<String, String> {
    qr::svg(&text)
}

/// The big screen is its own window, to be dragged onto a projector while the
/// arbiter keeps working in the main one.
#[tauri::command(async)]
fn open_screen(app: tauri::AppHandle, index: usize) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("screen") {
        window.close().map_err(|e| e.to_string())?;
    }
    WebviewWindowBuilder::new(&app, "screen", WebviewUrl::App("index.html".into()))
        .title("Ason Chess Manager")
        .inner_size(1280.0, 720.0)
        .initialization_script(format!("window.__SCREEN__ = {index};"))
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(share::Sharing::default());
            app.manage(ratings::Lists::default());
            app.manage(Store::open(dir.join("tournaments.json"))?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list,
            undo,
            redo,
            set_form,
            save_card,
            preview_trf,
            import_trf,
            import_trf_players,
            trf_check, engine_says,
            generate_latin,
            bench_absent,
            create,
            import_tournament,
            add_players,
            check_in,
            entered_names,
            set_numbering,
            number_changes,
            sort_numbers,
            move_number,
            mark_paid,
            update_player,
            remove_player,
            set_options,
            pair,
            pair_by_hand,
            delete_last_round,
            pair_again,
            rename_tournament,
            set_cancelled,
            delete_tournament,
            split_tournament,
            set_result,
            record_result,
            changes,
            swap_colors,
            flip_colors,
            set_absences,
            withdraw,
            reinstate,
            set_bye_rules,
            set_prize_table,
            set_ranking,
            draw_lots,
            undo_lots,
            standings_after,
            checks,
            explain,
            player_card,
            statistics,
            leave_paired_round,
            verify_result,
            correct_result,
            swap_players,
            adjust,
            check_adjust,
            repair_round,
            swap_rounds,
            verify_round,
            set_pairing_desk,
            publish_round,
            export,
            report,
            save_file,
            printing::has_printer,
            checklist,
            pgn::pgn_preview,
            pgn::pgn_import,
            pgn::pgn_view,
            ratings::rating_query,
            ratings::rating_manage,
            ratings::rating_import,
            ratings::rating_edit,
            download::rating_check,
            download::rating_download,
            download::rating_progress,
            download::rating_cancel,
            qr_code,
            open_screen,
            set_sharing,
            decide_registration,
            sharing
        ])
        .run(tauri::generate_context!())
        .expect("failed to start");
}
