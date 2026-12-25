//! The desktop commands for a web page: one JSON call in, one JSON reply out.
//! Tournaments live in memory; nothing leaves the page.

#[path = "../../../app/src-tauri/src/qr.rs"]
mod qr;
mod ratings;

use std::sync::Mutex;

use op_core::categories::Categories;
use op_core::pair_options::PairOptions;
use op_core::numbers::{Late, Numbering};
use op_core::adjust::{Consent, Op, TagRule};
use op_core::checks::Known;
use op_core::prizes::PrizeTable;
use op_core::trf::{self, Points};
use op_core::organize;
use op_core::shelf::Shelf;
use op_core::{file_name, pgn, views, ByeRules, ByeType, Repair, Card, Form, Error, GameResult, Info, Player, Ranking, Scoring, System, TieBreakSpec, Tournament};
use serde::Deserialize;
use serde_json::{json, Value};

use op_core::reports::{Format, Request};

static ALL: Mutex<Vec<Tournament>> = Mutex::new(Vec::new());
static SHELF: std::sync::LazyLock<Mutex<Shelf>> = std::sync::LazyLock::new(Mutex::default);

#[derive(Deserialize)]
// Externally tagged: an internally tagged enum cannot read the number keys of
// `Player::requested`.
#[serde(rename_all = "snake_case", rename_all_fields = "camelCase")]
enum Call {
    /// Publication and the chess-results file (S17).
    Online { index: usize, call: op_core::online::Call },
    OnlineRead { index: usize, call: op_core::online::Call },
    CheckerRead { call: op_core::checker::Call },
    SetPhone { index: usize, settings: op_core::phone::Settings },
    /// Collaboration (S31): the desktop serves it; here for the member page's tests.
    CrewManage { index: usize, change: op_core::phone::crew::Manage },
    CrewJoin { index: usize, invite: String, key: String, now: u64 },
    CrewApply { index: usize, key: String, request: op_core::phone::crew::Request, now: u64 },
    PhoneQueue { index: usize },
    Deviations { index: usize },
    /// The association's rating service (S22): its state comes in and goes out.
    Federation { state: Option<op_core::federation::Book>, request: op_core::federation::Request },
    Filing { index: usize, change: op_core::filing::Change },
    FilingView { index: usize, today: String, config: String },
    FilingPack { index: usize, sections: Vec<usize>, ask: op_core::filing::Ask },
    PhoneAct { index: usize, action: op_core::phone::Action },
    /// What a phone or a board sent; the desktop takes it through its server.
    PhoneSubmit { index: usize, report: op_core::phone::Incoming, now: u64 },
    DeputyView { index: usize, code: String },
    ScreenData { index: usize, options: op_core::screen::Options },
    LiveBoards { index: usize, pgn: String, boards: Vec<u32>, now: u64 },
    GenerateEvent { params: op_core::generator::Params, name: String },
    PostReport { index: usize },
    List {},
    Undo {},
    Changes { index: usize },
    Redo {},
    /// `journal` and `copies` are what the browser kept beside the events.
    Load { all: Vec<Tournament>, #[serde(default)] journal: Vec<String>, #[serde(default)] copies: Vec<String>, #[serde(default)] upgrade: bool },
    /// What has to be stored since the last time of asking.
    Out {},
    /// The copies to put damaged data back from, one an event.
    Newest { copies: Vec<String> },
    /// The time, which the core has no clock for.
    Stamp { at: u64 },
    Shelf { call: op_core::shelf::Call },
    ShelfRead { call: op_core::shelf::Call },
    Organize { call: organize::Call },
    OrganizeRead { call: organize::Call },
    Save {},
    TeamChange { index: usize, change: op_core::team::TeamChange },
    TeamView { index: usize },
    Create { name: String, system: System, rounds: u32 },
    Sample { kind: op_core::sample::Example, chinese: bool },
    ImportTournament { text: String },
    PreviewTrf { text: String, points: Option<Points> },
    ImportTrf { text: String, points: Option<Points> },
    ImportTrfPlayers { index: usize, text: String },
    TrfCheck { index: usize },
    GenerateLatin { index: usize },
    EngineSays { index: usize },
    AddPlayers { index: usize, text: String, #[serde(default)] late: Late, #[serde(default)] at: String },
    SetNumbering { index: usize, rules: Numbering },
    CheckIn { index: usize, numbers: Vec<u32>, present: bool },
    EnteredNames { text: String },
    NumberChanges { index: usize, rules: Numbering, keep: bool },
    SortNumbers { index: usize, rules: Numbering, keep: bool, reason: String, at: String },
    MoveNumber { index: usize, number: u32, to: u32, reason: String, at: String },
    UpdatePlayer { index: usize, number: u32, player: Player },
    RemovePlayer { index: usize, number: u32 },
    SetOptions { index: usize, info: Info, rounds: u32, cycles: u32, protect_club: bool, accelerated: bool, tie_breaks: Vec<TieBreakSpec>, rate_special: bool },
    QrCode { text: String },
    BenchAbsent { index: usize },
    SetForm { index: usize, form: Form, card: Card },
    SetChecklist { index: usize, checklist: op_core::checklist::Checklist },
    Checks { index: usize, known: Known },
    /// S34: what the data checks find, and their one-click corrections.
    Quality { index: usize, today: String, account: String },
    QualityHub { index: usize, today: String, account: String },
    QualityDraft { players: Vec<op_core::Player>, text: String },
    QualityAct { index: usize, act: op_core::office::quality::Act },
    QualitySections { index: usize, names: Vec<String> },
    Pair {
        index: usize,
        #[serde(default)]
        ignored: Vec<String>,
        #[serde(default)]
        at: String,
        #[serde(default)]
        options: Option<PairOptions>,
    },
    PairPreview { index: usize },
    PairConflicts { index: usize },
    SetSystem { index: usize, system: System },
    MarkPaid { index: usize, text: String },
    PairByHand { index: usize, boards: Vec<(u32, u32)>, byes: Vec<(u32, ByeType)> },
    DeleteLastRound { index: usize },
    PairAgain { index: usize },
    RenameTournament { index: usize, name: String },
    SetCancelled { index: usize, cancelled: bool },
    DeleteTournament { index: usize },
    SetResult { index: usize, round: usize, board: usize, result: Option<GameResult> },
    /// `SetResult` without the reply: working out every table takes longer
    /// than a key press may.
    RecordResult { index: usize, round: usize, board: usize, result: Option<GameResult> },
    SwapColors { index: usize, round: usize, board: usize },
    FlipColors { index: usize, round: usize, board: usize },
    VerifyResult { index: usize, round: usize, board: usize, matched: bool },
    SetAbsences { index: usize, number: u32, changes: Vec<(u32, Option<ByeType>)>, note: String, overrule: bool },
    Withdraw { index: usize, number: u32, from: u32, counts: bool },
    Reinstate { index: usize, number: u32 },
    LeavePairedRound { index: usize, number: u32, kind: ByeType, withdraw: bool, repair: Repair, overrule: bool },
    SetByeRules { index: usize, rules: ByeRules },
    SetPrizeTable { index: usize, table: PrizeTable, excluded: Vec<u32> },
    SetCategories { index: usize, categories: Categories },
    SetDiscipline { index: usize, discipline: op_core::Discipline },
    CategoryView { index: usize, draft: Option<Categories>, rounds: u32, year: i32 },
    CorrectResult { index: usize, round: usize, board: usize, result: GameResult },
    SwapPlayers { index: usize, a: u32, b: u32 },
    DecideRegistration { index: usize, place: usize, accept: bool },
    Signup { index: usize, action: op_core::signup::Action },
    /// What the local web server answers on the desktop (S21).
    Public { index: usize, request: op_core::signup::Request, now: String, seed: String },
    Adjust { index: usize, round: u32, op: Op, consent: Consent },
    CheckAdjust { index: usize, round: u32, op: Op },
    RepairRound { index: usize, round: u32, keep_presets: bool, discard_results: bool, at: String },
    SwapRounds { index: usize, a: u32, b: u32, at: String },
    VerifyRound { index: usize, round: u32 },
    SetPairingDesk { index: usize, casual: bool, forbidden: Vec<[u32; 2]>, avoid_tags: bool, tag_rules: Vec<TagRule>, club_rounds: u32 },
    PublishRound { index: usize, round: u32 },
    ReviewRound { index: usize, round: u32 },
    MarkPrinted { index: usize, rounds: Vec<u32> },
    #[serde(rename_all = "camelCase")]
    SetRoundOptions { index: usize, review_before_publish: bool, public_explanations: bool },
    PgnPreview { index: usize, text: String, options: pgn::Options },
    PgnImport { index: usize, text: String, options: pgn::Options },
    PgnView { index: usize, round: usize, board: usize },
    Checklist { index: usize },
    Export { index: usize, kind: String },
    Report { index: usize, request: Request, format: Format },
    SetRanking { index: usize, scoring: Scoring, ranking: Ranking },
    DrawLots { index: usize, at: u64, seed: u64 },
    UndoLots { index: usize },
    SetSwapLast { index: usize, on: bool },
    SetTwoGames { index: usize, on: bool },
    SetKnockout { index: usize, groups: u32, qualifiers: u32, games: u32 },
    SetGroupPlaces { index: usize, group: u32, order: Vec<u32> },
    DrawNumbers { index: usize, numbers: Vec<u32>, seed: u32 },
    StandingsAfter { index: usize, rounds: u32 },
    Explain { index: usize, number: u32, tie: usize, rounds: u32 },
    PairingExplain { index: usize, round: u32, board: usize, recompute: bool },
    PairingWhyNot { index: usize, round: u32, player: u32, other: u32 },
    PairingCandidates { index: usize, round: u32, player: u32 },
    PlayerCard { index: usize, number: u32, rounds: u32 },
    Statistics { index: usize, rounds: u32, today: String },
    RatingQuery { index: Option<usize>, query: op_core::ratings::Query },
    RatingManage { change: op_core::ratings::Manage },
    RatingImport { upload: op_core::ratings::Upload },
    RatingSave {},
    RatingLoad { meta: op_core::ratings::Meta, texts: Vec<(u32, String)> },
    RatingEdit { index: usize, edit: op_core::ratings::Edit },
}

fn run(call: Call, all: &mut Vec<Tournament>) -> Result<Value, Error> {
    fn at(all: &mut [Tournament], index: usize) -> Result<&mut Tournament, Error> {
        all.get_mut(index).ok_or(Error::NoSuchEntry)
    }
    match call {
        // Undo and redo are done by `reply`, which holds the history.
        Call::List {} | Call::Undo {} | Call::Redo {} | Call::Changes { .. } => {}
        Call::Load { all: saved, .. } => {
            if !saved.iter().all(Tournament::consistent) {
                return Err(Error::NoSuchEntry);
            }
            *all = saved;
        }
        Call::Save {} => return Ok(json!(all)),
        Call::Sample { kind, chinese } => all.push(Tournament::example(kind, chinese)?),
        Call::Create { name, system, rounds } => {
            if name.trim().is_empty() {
                return Err(Error::EmptyName);
            }
            all.push(Tournament::new(&name, system, rounds));
        }
        Call::ImportTournament { text } => {
            let is_json = text.trim_start_matches('\u{feff}').trim_start().starts_with('{');
            all.push(if is_json { Tournament::from_json(&text)? } else { Tournament::from_trf(&text)? });
        }
        Call::PreviewTrf { text, points } => {
            return Ok(match trf::preview(&text, points) {
                Ok(preview) => json!({ "preview": preview }),
                Err(error) => json!({ "error": error }),
            })
        }
        Call::ImportTrf { text, points } => all.push(trf::read(&text, points).map_err(|_| Error::BadFile)?.tournament),
        Call::ImportTrfPlayers { index, text } => at(all, index)?.add_trf_players(&text)?,
        Call::TrfCheck { index } => return Ok(json!(at(all, index)?.trf_check())),
        Call::EngineSays { index } => return Ok(json!(at(all, index)?.engine_says())),
        Call::GenerateLatin { index } => at(all, index)?.generate_latin(),
        Call::AddPlayers { index, text, late, at: time } => at(all, index)?.add_text_late(&text, late, &time)?,
        Call::CheckIn { index, numbers, present } => at(all, index)?.check_in(&numbers, present)?,
        Call::EnteredNames { text } => return Ok(json!(op_core::numbers::entered_names(&text))),
        Call::SetNumbering { index, rules } => at(all, index)?.set_numbering(rules)?,
        Call::NumberChanges { index, rules, keep } => return Ok(json!(at(all, index)?.number_changes(&rules, keep))),
        Call::SortNumbers { index, rules, keep, reason, at: time } => at(all, index)?.sort_numbers(rules, keep, &reason, &time)?,
        Call::MoveNumber { index, number, to, reason, at: time } => at(all, index)?.move_number(number, to, &reason, &time)?,
        Call::UpdatePlayer { index, number, player } => at(all, index)?.update_player(number, player)?,
        Call::RemovePlayer { index, number } => at(all, index)?.remove_player(number)?,
        Call::SetOptions { index, info, rounds, cycles, protect_club, accelerated, tie_breaks, rate_special } =>
            at(all, index)?.set_options(info, rounds, cycles, protect_club, accelerated, tie_breaks, rate_special)?,
        Call::QrCode { text } => return Ok(json!(qr::svg(&text).map_err(|_| Error::BadFile)?)),
        Call::BenchAbsent { index } => at(all, index)?.bench_absent()?,
        Call::SetForm { index, form, card } => at(all, index)?.set_form(form, card),
        Call::SetChecklist { index, checklist } => at(all, index)?.set_checklist(checklist),
        Call::MarkPaid { index, text } => {
            at(all, index)?.mark_paid(&text);
        }
        Call::Pair { index, ignored, at: time, options } => {
            at(all, index)?.pair_with(options.as_ref(), &ignored, &time)?;
            at(all, index)?.note_versions();
        }
        Call::PairPreview { index } => return Ok(json!(at(all, index)?.pair_preview())),
        Call::PairConflicts { index } => return Ok(json!(at(all, index)?.pair_conflicts())),
        Call::SetSystem { index, system } => at(all, index)?.set_system(system)?,
        Call::PairByHand { index, boards, byes } => {
            at(all, index)?.pair_by_hand(&boards, &byes)?;
            at(all, index)?.note_versions();
        }
        Call::RenameTournament { index, name } => at(all, index)?.rename(&name)?,
        Call::SetCancelled { index, cancelled } => at(all, index)?.cancelled = cancelled,
        Call::DeleteTournament { index } => {
            at(all, index)?;
            all.remove(index);
        }
        Call::Organize { call } | Call::OrganizeRead { call } => {
            let lists = if call.wants_lists() { Some(ratings::lists()?) } else { None };
            return organize::run(all, call, lists.as_ref().and_then(|l| l.as_ref()));
        }
        Call::TeamChange { index, change } => at(all, index)?.change_teams(change)?,
        Call::TeamView { index } => return Ok(json!(at(all, index)?.team_view()?)),
        Call::PairAgain { index } => {
            at(all, index)?.pair_again()?;
            at(all, index)?.note_versions();
        }
        Call::DeleteLastRound { index } => {
            at(all, index)?.delete_last_round();
        }
        Call::SetResult { index, round, board, result } => at(all, index)?.set_result(round, board, result)?,
        Call::RecordResult { index, round, board, result } => {
            at(all, index)?.set_result(round, board, result)?;
            return Ok(Value::Null);
        }
        Call::SwapColors { index, round, board } => at(all, index)?.swap_colors(round, board)?,
        Call::FlipColors { index, round, board } => at(all, index)?.flip_colors(round, board)?,
        Call::VerifyResult { index, round, board, matched } => at(all, index)?.verify_result(round, board, matched)?,
        Call::SetAbsences { index, number, changes, note, overrule } => at(all, index)?.set_absences(number, &changes, &note, overrule)?,
        Call::Withdraw { index, number, from, counts } => at(all, index)?.withdraw(number, from, counts)?,
        Call::Reinstate { index, number } => at(all, index)?.reinstate(number)?,
        Call::LeavePairedRound { index, number, kind, withdraw, repair, overrule } => {
            at(all, index)?.leave_paired_round(number, kind, withdraw, repair, overrule)?
        }
        Call::SetByeRules { index, rules } => at(all, index)?.set_bye_rules(rules)?,
        Call::SetPrizeTable { index, table, excluded } => at(all, index)?.set_prizes(table, &excluded),
        Call::SetCategories { index, categories } => at(all, index)?.set_categories(categories),
        Call::SetDiscipline { index, discipline } => at(all, index)?.discipline = discipline,
        Call::CategoryView { index, draft, rounds, year } => return Ok(json!(at(all, index)?.category_view(draft, rounds, year))),
        Call::CorrectResult { index, round, board, result } => at(all, index)?.correct_result(round, board, result)?,
        Call::SwapPlayers { index, a, b } => at(all, index)?.swap_players(a, b)?,
        Call::DecideRegistration { index, place, accept } => at(all, index)?.decide_registration(place, accept)?,
        Call::Signup { index, action } => at(all, index)?.signup(action)?,
        Call::Federation { state, request } => return Ok(op_core::federation::call(state, request)),
        Call::Filing { index, change } => at(all, index)?.filing_change(change)?,
        Call::FilingView { index, today, config } => return Ok(at(all, index)?.filing_view(&today, &config)),
        Call::FilingPack { index, sections, ask } => {
            let others: Vec<Tournament> = sections.iter().filter(|&&i| i != index).filter_map(|&i| all.get(i).cloned()).collect();
            return Ok(match at(all, index)?.filing_pack(&others, &ask) {
                Ok(pack) => json!({ "pack": pack }),
                Err(refused) => json!({ "refused": refused }),
            });
        }
        Call::Public { index, request, now, seed } => return Ok(json!(at(all, index)?.answer(request, &now, &seed)?)),
        Call::Adjust { index, round, op, consent } => at(all, index)?.adjust(round, &op, &consent)?,
        Call::CheckAdjust { index, round, op } => return Ok(json!(at(all, index)?.check_adjust(round, &op)?)),
        Call::RepairRound { index, round, keep_presets, discard_results, at: time } => at(all, index)?.repair_round(round, keep_presets, discard_results, &time)?,
        Call::SwapRounds { index, a, b, at: time } => at(all, index)?.swap_rounds(a, b, &time)?,
        Call::VerifyRound { index, round } => return Ok(json!(at(all, index)?.verify_round(round)?)),
        Call::SetPairingDesk { index, casual, forbidden, avoid_tags, tag_rules, club_rounds } => {
            at(all, index)?.set_pairing_desk(casual, forbidden, avoid_tags, tag_rules, club_rounds)?
        }
        Call::PublishRound { index, round } => at(all, index)?.publish_round(round)?,
        Call::ReviewRound { index, round } => at(all, index)?.review_round(round)?,
        Call::MarkPrinted { index, rounds } => at(all, index)?.mark_printed(&rounds),
        Call::SetRoundOptions { index, review_before_publish, public_explanations } => at(all, index)?.set_round_options(review_before_publish, public_explanations),
        Call::PgnPreview { index, text, options } => return Ok(json!(at(all, index)?.pgn_preview(&text, &options)?)),
        Call::PgnImport { index, text, options } => at(all, index)?.pgn_import(&text, &options)?,
        Call::PgnView { index, round, board } => return Ok(json!(at(all, index)?.pgn_replay(round, board))),
        Call::Checklist { index } => return Ok(json!(at(all, index)?.checklist())),
        Call::SetRanking { index, scoring, ranking } => {
            let t = at(all, index)?;
            (t.scoring, t.ranking) = (scoring, ranking);
        }
        Call::DrawLots { index, at: time, seed } => at(all, index)?.draw_lots(time, seed),
        Call::UndoLots { index } => at(all, index)?.undo_lots(),
        Call::SetSwapLast { index, on } => at(all, index)?.set_swap_last(on)?,
        Call::SetTwoGames { index, on } => at(all, index)?.set_two_games(on)?,
        Call::SetKnockout { index, groups, qualifiers, games } => at(all, index)?.set_knockout(groups, qualifiers, games)?,
        Call::SetGroupPlaces { index, group, order } => at(all, index)?.set_group_places(group, &order)?,
        Call::DrawNumbers { index, numbers, seed } => at(all, index)?.draw_numbers(&numbers, seed)?,
        Call::SetPhone { index, settings } => at(all, index)?.set_phone(settings)?,
        Call::CrewManage { index, change } => return Ok(json!(at(all, index)?.crew_manage(change))),
        Call::CrewJoin { index, invite, key, now } => return Ok(json!(at(all, index)?.crew_join(&invite, &key, now).map_err(str::to_owned))),
        Call::CrewApply { index, key, request, now } => return Ok(json!(at(all, index)?.crew_apply(&key, request, now).map_err(str::to_owned))),
        Call::Deviations { index } => {
            let t = at(all, index)?;
            return Ok(json!((t.deviations(), t.deviations_text())));
        }
        Call::PhoneQueue { index } => return Ok(json!(at(all, index)?.phone_queue())),
        Call::PhoneAct { index, action } => at(all, index)?.phone_act(action)?,
        Call::PhoneSubmit { index, report, now } => {
            let taken = at(all, index)?.phone_submit(report, now);
            return Ok(match taken {
                Ok(taken) => json!({ "taken": taken }),
                Err(refused) => json!({ "refused": refused }),
            });
        }
        Call::DeputyView { index, code } => return Ok(json!(at(all, index)?.deputy_view(&code))),
        Call::ScreenData { index, options } => return Ok(json!(at(all, index)?.screen_data(&options))),
        // Reports only ever wait for the arbiter: no step to undo.
        Call::LiveBoards { index, pgn, boards, now } => {
            let t = at(all, index)?;
            let live = t.live_boards(&pgn, &boards);
            t.live_report(&live, now);
            return Ok(json!({ "boards": live, "connected": !pgn.is_empty() }));
        }
        Call::Checks { index, known } => return Ok(json!(at(all, index)?.checks(&known))),
        Call::Quality { index, today, account } => return Ok(json!(op_core::office::quality::findings(all, index, &today, &account, ratings::lists()?.as_ref()))),
        Call::QualityHub { index, today, account } => return Ok(json!(op_core::office::quality::hub(all, index, &today, &account, ratings::lists()?.as_ref()))),
        Call::QualityDraft { players, text } => return Ok(json!(op_core::office::quality::draft(players, &text))),
        Call::QualityAct { index, act } => at(all, index)?.quality_act(&act)?,
        Call::QualitySections { index, names } => op_core::office::quality::fill_sections(all, index, &names),
        Call::StandingsAfter { index, rounds } => return Ok(json!(at(all, index)?.standings_after(rounds))),
        Call::Explain { index, number, tie, rounds } => return Ok(json!(at(all, index)?.explain(number, tie, rounds))),
        Call::PairingExplain { index, round, board, recompute } => return Ok(json!(at(all, index)?.explain_pairing(round, board, recompute)?)),
        Call::PairingWhyNot { index, round, player, other } => return Ok(json!(at(all, index)?.why_not(round, player, other)?)),
        Call::PairingCandidates { index, round, player } => return Ok(json!(at(all, index)?.candidates(round, player)?)),
        Call::PlayerCard { index, number, rounds } => return Ok(json!(at(all, index)?.player_card(number, rounds))),
        Call::Statistics { index, rounds, today } => return Ok(json!(at(all, index)?.statistics(rounds, &today))),
        Call::Report { index, request, format } => return Ok(json!(at(all, index)?.report(&request, format))),
        Call::Online { index, call } => {
            let answer = op_core::online::call(at(all, index)?, call);
            return Ok(json!({ "answer": answer, "all": views(all) }));
        }
        Call::OnlineRead { index, call } => return Ok(op_core::online::call(&mut at(all, index)?.clone(), call)),
        Call::CheckerRead { call } => return call.run(all),
        Call::GenerateEvent { params, name } => all.push(op_core::generator::generate(&params, &name)?),
        Call::PostReport { index } => return Ok(json!(at(all, index)?.post_report())),
        Call::Export { index, kind } => {
            let t = at(all, index)?;
            let (text, extension) = t.export(&kind)?;
            return Ok(json!({ "name": file_name(&t.name, extension), "text": text }));
        }
        Call::RatingEdit { index, edit } => ratings::edit(at(all, index)?, edit)?,
        // Answered by `reply`, which holds the shelf.
        Call::Out {} | Call::Newest { .. } | Call::Stamp { .. } | Call::Shelf { .. } | Call::ShelfRead { .. } => {}
        // Answered by `reply`: they touch the lists, not the events.
        Call::RatingQuery { .. } | Call::RatingManage { .. } | Call::RatingImport { .. } | Call::RatingSave {} | Call::RatingLoad { .. } => {}
    }
    Ok(json!(views(all)))
}

fn answered(result: Result<Value, &'static str>) -> Value {
    match result {
        Ok(value) => json!({ "ok": value }),
        Err(error) => json!({ "error": error }),
    }
}

fn reply(input: &[u8]) -> Value {
    let Ok(call) = serde_json::from_slice::<Call>(input) else { return json!({ "error": "engine" }) };
    let Ok(mut all) = ALL.lock() else { return json!({ "error": "engine" }) };
    let Ok(mut shelf) = SHELF.lock() else { return json!({ "error": "engine" }) };
    match call {
        Call::Undo {} => {
            shelf.undo(&mut all);
        }
        Call::Redo {} => {
            shelf.redo(&mut all);
        }
        Call::Changes { index } => return json!({ "ok": shelf.history.list(&all, index) }),
        Call::Load { all: saved, journal, copies, upgrade } => {
            if !saved.iter().all(Tournament::consistent) {
                return json!({ "error": Error::BadFile.code() });
            }
            *all = saved;
            shelf.load(&journal, &copies, &all);
            if upgrade {
                shelf.upgrade(&mut all);
            } else {
                shelf.number(&mut all);
            }
            return json!({ "ok": views(&all) });
        }
        Call::Out {} => return json!({ "ok": shelf.take_out() }),
        Call::Newest { copies } => {
            shelf.load(&[], &copies, &[]);
            let (ids, at) = shelf.newest();
            return json!({ "ok": { "ids": ids, "at": at } });
        }
        Call::Stamp { at } => {
            shelf.history.stamp.at = at;
            return json!({ "ok": null });
        }
        Call::Shelf { call } | Call::ShelfRead { call } => {
            return match shelf.run(call, &mut all) {
                Ok(value) => json!({ "ok": value }),
                Err(error) => json!({ "error": error.code() }),
            }
        }
        Call::RatingQuery { index, query } => return answered(ratings::query(index.and_then(|i| all.get(i)), query)),
        Call::RatingManage { change } => return answered(ratings::manage(change)),
        Call::RatingImport { upload } => return answered(ratings::import(upload)),
        Call::RatingSave {} => return answered(ratings::save()),
        Call::RatingLoad { meta, texts } => return answered(ratings::load(meta, texts)),
        _ => {}
    }
    // A check of a result is not something undo takes back.
    // Nor is what a phone sent, nor who may send. A deputy's word that went
    // straight in is kept with it: undo takes the result back through the queue.
    let unrecorded = matches!(call, Call::Undo {} | Call::Redo {} | Call::VerifyResult { .. } | Call::SetPhone { .. } | Call::SetChecklist { .. } | Call::CrewManage { .. } | Call::CrewJoin { .. } | Call::CrewApply { .. });
    // Kept only if the change succeeds, as on the desktop.
    let mut next = all.clone();
    let done = run(call, &mut next).and_then(|value| Shelf::guard(&all, &next).map(|()| value));
    match done {
        Ok(mut value) => {
            // The events just answered with had no numbers yet.
            let at = shelf.history.stamp.at;
            let stamped = next.iter_mut().fold(false, |any, t| t.stamp_publications(at) || any);
            if (shelf.number(&mut next) || stamped) && value.is_array() {
                value = json!(views(&next));
            }
            let before = std::mem::replace(&mut *all, next);
            // Only a report that changed a result is a step.
            let waiting = value.get("taken").is_some_and(|taken| taken != "applied") || value.get("refused").is_some();
            if !unrecorded && !waiting {
                shelf.changed(before, &all);
            }
            json!({ "ok": value })
        }
        Err(error) => json!({ "error": error.code() }),
    }
}

/// Room for the caller to write a request into. `handle` takes it back.
#[no_mangle]
pub extern "C" fn alloc(length: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; length].into_boxed_slice()).cast()
}

/// Takes a request and returns where the reply is: address in the high half,
/// length in the low. The caller frees it with `free`.
///
/// # Safety
/// `pointer` and `length` must be what `alloc` returned and was asked for.
#[no_mangle]
pub unsafe extern "C" fn handle(pointer: *mut u8, length: usize) -> u64 {
    let input = Box::from_raw(std::ptr::slice_from_raw_parts_mut(pointer, length));
    let out = reply(&input).to_string().into_bytes().into_boxed_slice();
    let length = out.len() as u64;
    ((Box::into_raw(out).cast::<u8>() as u64) << 32) | length
}

/// # Safety
/// `pointer` and `length` must come from `handle`.
#[no_mangle]
pub unsafe extern "C" fn free(pointer: *mut u8, length: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(pointer, length)));
}
