#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod checker;
mod crew;
mod download;
mod filing;
mod files;
mod lan;
mod live;
mod online;
mod quality;
mod organize;
mod team;
mod pgn;
mod printing;
mod qr;
mod screen;
mod share;
mod ratings;
mod rounds;
mod store;
mod shelf;

use op_core::{Card, Detail, Error, Form, Info, Player, Ranking, Scoring, Standing, System, TieBreakSpec, Tournament, View};
use op_core::trf::{self, Points};
use op_core::TrfCheck;
use store::Store;
use op_core::numbers::{Late, Numbering};
use op_core::stats::{PlayerCard, Statistics};
use tauri::{Manager, State};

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
        live::set_sharing(app.clone(), None, false, None)?;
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

/// Makes one of the built-in examples anew (S32).
#[tauri::command(async)]
fn sample(store: State<Store>, kind: op_core::sample::Example, chinese: bool) -> Reply {
    store.change(|all| {
        all.push(Tournament::example(kind, chinese)?);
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
    live::set_sharing(app.clone(), None, false, None)?;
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
    store.edit(index, |t| t.set_options(info, rounds, cycles, protect_club, accelerated, tie_breaks, rate_special))
}

#[tauri::command(async)]
fn set_ranking(store: State<Store>, index: usize, scoring: Scoring, ranking: Ranking) -> Reply {
    store.edit(index, |t| {
        (t.scoring, t.ranking) = (scoring, ranking);
        Ok(())
    })
}

#[tauri::command(async)]
fn set_swap_last(store: State<Store>, index: usize, on: bool) -> Reply {
    store.edit(index, |t| t.set_swap_last(on))
}

#[tauri::command(async)]
fn set_two_games(store: State<Store>, index: usize, on: bool) -> Reply {
    store.edit(index, |t| t.set_two_games(on))
}

#[tauri::command(async)]
fn set_knockout(store: State<Store>, index: usize, groups: u32, qualifiers: u32, games: u32) -> Reply {
    store.edit(index, |t| t.set_knockout(groups, qualifiers, games))
}

#[tauri::command(async)]
fn set_group_places(store: State<Store>, index: usize, group: u32, order: Vec<u32>) -> Reply {
    store.edit(index, |t| t.set_group_places(group, &order))
}

#[tauri::command(async)]
fn draw_numbers(store: State<Store>, index: usize, numbers: Vec<u32>, seed: u32) -> Reply {
    store.edit(index, |t| t.draw_numbers(&numbers, seed))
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

#[tauri::command]
fn set_checklist(store: State<Store>, index: usize, checklist: op_core::checklist::Checklist) -> Reply {
    store.mark(index, |t| {
        t.set_checklist(checklist);
        Ok(())
    })?;
    store.views()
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

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(share::Sharing::default());
            app.manage(lan::Chosen::default());
            app.manage(screen::Shown::default());
            app.manage(ratings::Lists::default());
            app.manage(Store::open(dir.join("tournaments.json"))?);
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                shelf::tick(&handle);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list,
            online::online,
            online::online_read,
            online::post_report,
            checker::checker_read,
            checker::generate_event,
            shelf::shelf,
            shelf::shelf_read,
            shelf::save_status,
            shelf::recover,
            shelf::set_backup,
            shelf::focus_other,
            undo,
            redo,
            set_form,
            set_checklist,
            files::save_card,
            files::reveal_file,
            preview_trf,
            import_trf,
            import_trf_players,
            trf_check, engine_says,
            generate_latin,
            rounds::bench_absent,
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
            rounds::pair,
            rounds::pair_by_hand,
            rounds::delete_last_round,
            rounds::pair_again,
            rename_tournament,
            set_cancelled,
            delete_tournament,
            organize::organize,
            organize::organize_read,
            team::team_change,
            team::team_view,
            rounds::set_result,
            rounds::record_result,
            changes,
            rounds::swap_colors,
            rounds::flip_colors,
            rounds::set_absences,
            rounds::withdraw,
            rounds::reinstate,
            rounds::set_bye_rules,
            rounds::set_prize_table,
            rounds::set_categories,
            rounds::set_discipline,
            rounds::pair_preview,
            rounds::pair_conflicts,
            rounds::set_system,
            rounds::cancel_pair,
            rounds::category_view,
            set_ranking,
            draw_lots,
            set_swap_last,
            draw_numbers,
            set_two_games,
            set_knockout,
            set_group_places,
            undo_lots,
            standings_after,
            rounds::checks,
            quality::quality,
            quality::quality_draft,
            quality::quality_hub,
            quality::quality_act,
            quality::quality_sections,
            explain,
            player_card,
            statistics,
            rounds::leave_paired_round,
            rounds::verify_result,
            rounds::correct_result,
            rounds::swap_players,
            rounds::adjust,
            rounds::check_adjust,
            rounds::repair_round,
            rounds::swap_rounds,
            rounds::verify_round,
            rounds::set_pairing_desk,
            rounds::publish_round,
            rounds::review_round,
            rounds::mark_printed,
            rounds::set_round_options,
            files::export,
            files::report,
            files::save_file,
            printing::has_printer,
            rounds::checklist,
            rounds::pairing_explain,
            rounds::pairing_why_not,
            rounds::pairing_candidates,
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
            live::qr_code,
            screen::open_screen,
            screen::screen_data,
            screen::live_boards,
            screen::displays,
            screen::screen_fullscreen,
            screen::set_screen,
            screen::screen_sharing,
            live::set_sharing,
            live::decide_registration,
            live::signup,
            filing::federation,
            filing::filing,
            filing::filing_view,
            filing::filing_pack,
            filing::filing_config,
            live::sharing,
            lan::set_lan,
            lan::lan_status,
            lan::lan_check,
            lan::table_cards,
            lan::set_phone,
            sample,
            crew::crew_state,
            crew::crew_manage,
            crew::deviations,
            lan::phone_queue,
            lan::phone_act
        ])
        .run(tauri::generate_context!())
        .expect("failed to start");
}
