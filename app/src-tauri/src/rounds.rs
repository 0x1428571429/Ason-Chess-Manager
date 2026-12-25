//! The commands that pair rounds and change them: results, byes and what the
//! arbiter does by hand.

use op_core::categories::{Categories, CategoryView};
use op_core::pair_options::{Conflict, PairOptions, PairPreview};
use op_core::{Error, System};
use std::sync::atomic::{AtomicBool, Ordering};
use op_core::adjust::{Consent, Difference, Op, TagRule, Verdict};
use op_core::checks::{Finding, Known};
use op_core::prizes::PrizeTable;
use op_core::{Candidate, Explanation, WhyNot};
use op_core::{ByeRules, ByeType, Check, GameResult, Repair};
use tauri::State;

use crate::{Reply, Store};

#[tauri::command(async)]
pub fn checks(store: State<Store>, index: usize, known: Known) -> Result<Vec<Finding>, String> {
    store.read(index, |t| t.checks(&known))
}

#[tauri::command(async)]
pub fn pair(store: State<Store>, index: usize, ignored: Option<Vec<String>>, at: Option<String>, options: Option<PairOptions>) -> Reply {
    STOPPED.store(false, Ordering::SeqCst);
    store.edit(index, |t| {
        t.pair_with(options.as_ref(), &ignored.unwrap_or_default(), &at.unwrap_or_default())?;
        t.note_versions();
        // The engine cannot be interrupted; a cancelled round is thrown away.
        if STOPPED.load(Ordering::SeqCst) { Err(Error::PairingStopped) } else { Ok(()) }
    })
}

static STOPPED: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub fn cancel_pair() {
    STOPPED.store(true, Ordering::SeqCst);
}

#[tauri::command(async)]
pub fn pair_preview(store: State<Store>, index: usize) -> Result<PairPreview, String> {
    store.read(index, |t| t.pair_preview())
}

#[tauri::command(async)]
pub fn pair_conflicts(store: State<Store>, index: usize) -> Result<Vec<Conflict>, String> {
    store.read(index, |t| t.pair_conflicts())
}

#[tauri::command(async)]
pub fn set_system(store: State<Store>, index: usize, system: System) -> Reply {
    store.edit(index, |t| t.set_system(system))
}

#[tauri::command(async)]
pub fn pair_by_hand(store: State<Store>, index: usize, boards: Vec<(u32, u32)>, byes: Vec<(u32, ByeType)>) -> Reply {
    store.edit(index, |t| t.pair_by_hand(&boards, &byes).map(|()| t.note_versions()))
}

#[tauri::command(async)]
pub fn delete_last_round(store: State<Store>, index: usize) -> Reply {
    store.edit(index, |t| {
        t.delete_last_round();
        Ok(())
    })
}

#[tauri::command(async)]
pub fn pair_again(store: State<Store>, index: usize) -> Reply {
    store.edit(index, |t| t.pair_again().map(|()| t.note_versions()))
}

#[tauri::command(async)]
pub fn set_result(store: State<Store>, index: usize, round: usize, board: usize, result: Option<GameResult>) -> Reply {
    store.edit(index, |t| t.set_result(round, board, result))
}

#[tauri::command(async)]
pub fn record_result(store: State<Store>, index: usize, round: usize, board: usize, result: Option<GameResult>) -> Result<(), String> {
    store.record(index, |t| t.set_result(round, board, result))
}

#[tauri::command(async)]
pub fn swap_colors(store: State<Store>, index: usize, round: usize, board: usize) -> Reply {
    store.edit(index, |t| t.swap_colors(round, board))
}

#[tauri::command(async)]
pub fn flip_colors(store: State<Store>, index: usize, round: usize, board: usize) -> Reply {
    store.edit(index, |t| t.flip_colors(round, board))
}

#[tauri::command(async)]
pub fn set_absences(store: State<Store>, index: usize, number: u32, changes: Vec<(u32, Option<ByeType>)>, note: String, overrule: bool) -> Reply {
    store.edit(index, |t| t.set_absences(number, &changes, &note, overrule))
}

#[tauri::command(async)]
pub fn withdraw(store: State<Store>, index: usize, number: u32, from: u32, counts: bool) -> Reply {
    store.edit(index, |t| t.withdraw(number, from, counts))
}

#[tauri::command(async)]
pub fn reinstate(store: State<Store>, index: usize, number: u32) -> Reply {
    store.edit(index, |t| t.reinstate(number))
}

#[tauri::command(async)]
pub fn leave_paired_round(store: State<Store>, index: usize, number: u32, kind: ByeType, withdraw: bool, repair: Repair, overrule: bool) -> Reply {
    store.edit(index, |t| t.leave_paired_round(number, kind, withdraw, repair, overrule))
}

#[tauri::command(async)]
pub fn set_bye_rules(store: State<Store>, index: usize, rules: ByeRules) -> Reply {
    store.edit(index, |t| t.set_bye_rules(rules))
}

#[tauri::command(async)]
pub fn verify_result(store: State<Store>, index: usize, round: usize, board: usize, matched: bool) -> Result<(), String> {
    store.mark(index, |t| t.verify_result(round, board, matched))
}

#[tauri::command(async)]
pub fn correct_result(store: State<Store>, index: usize, round: usize, board: usize, result: GameResult) -> Reply {
    store.edit(index, |t| t.correct_result(round, board, result))
}

#[tauri::command(async)]
pub fn swap_players(store: State<Store>, index: usize, a: u32, b: u32) -> Reply {
    store.edit(index, |t| t.swap_players(a, b))
}

#[tauri::command(async)]
pub fn set_prize_table(store: State<Store>, index: usize, table: PrizeTable, excluded: Vec<u32>) -> Reply {
    store.edit(index, |t| {
        t.set_prizes(table, &excluded);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn set_discipline(store: State<Store>, index: usize, discipline: op_core::Discipline) -> Reply {
    store.edit(index, |t| {
        t.discipline = discipline;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn set_categories(store: State<Store>, index: usize, categories: Categories) -> Reply {
    store.edit(index, |t| {
        t.set_categories(categories);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn category_view(store: State<Store>, index: usize, draft: Option<Categories>, rounds: u32, year: i32) -> Result<CategoryView, String> {
    store.read(index, |t| t.category_view(draft, rounds, year))
}

#[tauri::command(async)]
pub fn adjust(store: State<Store>, index: usize, round: u32, op: Op, consent: Consent) -> Reply {
    store.edit(index, |t| t.adjust(round, &op, &consent))
}

#[tauri::command(async)]
pub fn check_adjust(store: State<Store>, index: usize, round: u32, op: Op) -> Result<Verdict, String> {
    store.read(index, |t| t.check_adjust(round, &op))?.map_err(|e| e.code())
}

#[tauri::command(async)]
pub fn repair_round(store: State<Store>, index: usize, round: u32, keep_presets: bool, discard_results: bool, at: String) -> Reply {
    store.edit(index, |t| t.repair_round(round, keep_presets, discard_results, &at))
}

#[tauri::command(async)]
pub fn swap_rounds(store: State<Store>, index: usize, a: u32, b: u32, at: String) -> Reply {
    store.edit(index, |t| t.swap_rounds(a, b, &at))
}

#[tauri::command(async)]
pub fn verify_round(store: State<Store>, index: usize, round: u32) -> Result<Vec<Difference>, String> {
    store.read(index, |t| t.verify_round(round))?.map_err(|e| e.code())
}

#[tauri::command(async)]
pub fn set_pairing_desk(store: State<Store>, index: usize, casual: bool, forbidden: Vec<[u32; 2]>, avoid_tags: bool, tag_rules: Vec<TagRule>, club_rounds: u32) -> Reply {
    store.edit(index, |t| t.set_pairing_desk(casual, forbidden, avoid_tags, tag_rules, club_rounds))
}

#[tauri::command(async)]
pub fn publish_round(store: State<Store>, index: usize, round: u32) -> Reply {
    store.edit(index, |t| t.publish_round(round))
}

#[tauri::command(async)]
pub fn pairing_explain(store: State<Store>, index: usize, round: u32, board: usize, recompute: bool) -> Result<Explanation, String> {
    store.read(index, |t| t.explain_pairing(round, board, recompute))?.map_err(|e| e.code())
}

#[tauri::command(async)]
pub fn pairing_why_not(store: State<Store>, index: usize, round: u32, player: u32, other: u32) -> Result<WhyNot, String> {
    store.read(index, |t| t.why_not(round, player, other))?.map_err(|e| e.code())
}

#[tauri::command(async)]
pub fn pairing_candidates(store: State<Store>, index: usize, round: u32, player: u32) -> Result<Vec<Candidate>, String> {
    store.read(index, |t| t.candidates(round, player))?.map_err(|e| e.code())
}

#[tauri::command(async)]
pub fn review_round(store: State<Store>, index: usize, round: u32) -> Reply {
    store.edit(index, |t| t.review_round(round))
}

#[tauri::command(async)]
pub fn mark_printed(store: State<Store>, index: usize, rounds: Vec<u32>) -> Reply {
    store.edit(index, |t| {
        t.mark_printed(&rounds);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn set_round_options(store: State<Store>, index: usize, review_before_publish: bool, public_explanations: bool) -> Reply {
    store.edit(index, |t| {
        t.set_round_options(review_before_publish, public_explanations);
        Ok(())
    })
}
#[tauri::command(async)]
pub fn bench_absent(store: State<Store>, index: usize) -> Reply {
    store.edit(index, |t| t.bench_absent())
}

#[tauri::command(async)]
pub fn checklist(store: State<Store>, index: usize) -> Result<Vec<Check>, String> {
    store.read(index, |t| t.checklist())
}
