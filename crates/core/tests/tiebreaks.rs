//! Tie-breaks and standings (spec S03), after FIDE C.07 of 1 March 2026.

mod fx;

use op_core::{
    Board, Bye, ByeType, Code, GameResult, Modifier, Player, Round, Scoring, System, TieBreakSpec, Tournament,
};

use GameResult::{BlackWins as L, Draw as D, WhiteForfeitWin as FW, WhiteWins as W};

const BH: TieBreakSpec = TieBreakSpec::new(Code::BH);
const BH_C1: TieBreakSpec = TieBreakSpec::with(Code::BH, Modifier::C1);
const SB: TieBreakSpec = TieBreakSpec::new(Code::SB);
const DE: TieBreakSpec = TieBreakSpec::new(Code::DE);
const WIN: TieBreakSpec = TieBreakSpec::new(Code::WIN);

/// Players numbered as listed, rated 2000, 1990 and so on.
fn event(count: u32, rounds: u32, ties: &[TieBreakSpec]) -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, rounds);
    t.add_players((0..count).map(|i| Player::named(&format!("P{i:02}"), Some(2000 - i * 10))).collect()).unwrap();
    t.tie_breaks = ties.to_vec();
    t
}

/// Adds a round as it was played: (white, black, result) and the byes.
fn round(t: &mut Tournament, games: &[(u32, u32, GameResult)], byes: &[(u32, ByeType)]) {
    t.rounds.push(Round {
        games: Default::default(),
        boards: games
            .iter()
            .map(|&(white, black, result)| Board { white, black, result: Some(result), manual: false, verified: None })
            .collect(),
        byes: byes
            .iter()
            .map(|&(player, kind)| Bye { player, kind, source: Default::default(), note: String::new() })
            .collect(),
        vacated: Vec::new(),
    });
}

fn value(t: &Tournament, number: u32, spec: TieBreakSpec) -> f64 {
    let k = t.tie_break_list().iter().position(|s| *s == spec).expect("in the list");
    t.standings().into_iter().find(|s| s.number == number).unwrap().values[k]
}

fn order(t: &Tournament) -> Vec<u32> {
    t.standings().iter().map(|s| s.number).collect()
}

fn points(t: &Tournament, number: u32) -> f64 {
    t.standings().into_iter().find(|s| s.number == number).unwrap().points
}

#[test]
fn t01_t02_a_code_may_repeat_only_with_another_modifier() {
    let mut t = event(2, 3, &[]);
    t.set_tie_breaks(vec![BH, BH_C1]);
    assert_eq!(t.tie_breaks, vec![BH, BH_C1]);
    t.set_tie_breaks(vec![BH, BH_C1, BH]);
    assert_eq!(t.tie_breaks, vec![BH, BH_C1]);
    // Ten at most, and a modifier the code has no use for is dropped.
    t.set_tie_breaks((0..15).map(|n| TieBreakSpec { limit: n, ..TieBreakSpec::new(Code::KS) }).collect());
    assert_eq!(t.tie_breaks.len(), 10);
    t.set_tie_breaks(vec![TieBreakSpec::with(Code::DE, Modifier::C1), DE]);
    assert_eq!(t.tie_breaks, vec![DE]);
}

#[test]
fn files_that_name_tie_breaks_in_one_word_still_open() {
    let mut t = event(2, 3, &[]);
    let mut saved = serde_json::to_value(&t).unwrap();
    saved["tieBreaks"] = serde_json::json!(["buchholzCut1", "directEncounter", "performance"]);
    let old: Tournament = serde_json::from_value(saved).unwrap();
    assert_eq!(old.tie_breaks, vec![BH_C1, DE, TieBreakSpec::new(Code::TPR)]);
    t.set_tie_breaks(vec![BH_C1]);
    assert_eq!(serde_json::to_value(&t).unwrap()["tieBreaks"], serde_json::json!([{"code": "BH", "modifier": "C1"}]));
}

/// S03 T04: A beats B, takes a half-point bye, then draws C. B ends on 2,
/// C on 1½, A on 2. `b_round_2` and `b_round_3` let B end elsewhere.
fn t04(b_round_2: GameResult, b_round_3: GameResult) -> Tournament {
    let mut t = event(6, 3, &[BH, BH_C1, SB, TieBreakSpec::with(Code::SB, Modifier::C1)]);
    round(&mut t, &[(1, 2, W), (3, 4, W), (5, 6, D)], &[]);
    round(&mut t, &[(2, 4, b_round_2), (5, 3, W), (6, 4, W)], &[(1, ByeType::Half)]);
    round(&mut t, &[(1, 3, D), (2, 5, b_round_3), (4, 6, D)], &[]);
    t
}

#[test]
fn t04_t05_a_bye_counts_as_a_dummy_and_is_cut_first() {
    let t = t04(W, W);
    assert_eq!((points(&t, 1), points(&t, 2), points(&t, 3)), (2.0, 2.0, 1.5));
    // 2 + 1.5 + the dummy: A's 2, capped at half the three rounds.
    assert_eq!(value(&t, 1, BH), 5.0);
    assert_eq!(value(&t, 1, BH_C1), 3.5);
}

#[test]
fn t05_the_missed_round_is_cut_even_when_an_opponent_scored_less() {
    // B ends on ½: the lowest contribution is B's, not the bye's 1.5.
    let t = t04(D, L);
    assert_eq!(points(&t, 2), 0.5);
    assert_eq!(value(&t, 1, BH), 0.5 + 1.5 + 1.5);
    assert_eq!(value(&t, 1, BH_C1), 0.5 + 1.5);
    // Sonneborn-Berger: the higher of the missed round's product (.75) and
    // the lowest opponent's (.5 × 1) goes.
    assert_eq!(value(&t, 1, SB), 0.5 + 0.75 + 0.75);
    assert_eq!(value(&t, 1, TieBreakSpec::with(Code::SB, Modifier::C1)), 1.25);
}

#[test]
fn t06_a_round_missed_at_the_end_counts_as_a_draw_for_opponents() {
    for kind in [ByeType::Half, ByeType::Zero] {
        let mut t = event(4, 3, &[BH]);
        round(&mut t, &[(1, 2, W), (3, 4, D)], &[]);
        round(&mut t, &[(3, 1, D), (2, 4, D)], &[]);
        round(&mut t, &[(2, 3, D)], &[(1, kind), (4, ByeType::Zero)]);
        let own = if kind == ByeType::Half { 2.0 } else { 1.5 };
        assert_eq!(points(&t, 1), own);
        // Player 2 met 1, 4 and 3; player 1 counts 2.0 either way (16.3.2).
        let others = |n| points(&t, n) + if n == 4 { 0.5 } else { 0.0 };
        assert_eq!(value(&t, 2, BH), 2.0 + others(4) + others(3), "{kind:?}");
    }
}

#[test]
fn t07_the_winner_of_their_game_is_first() {
    let mut t = event(4, 2, &[DE]);
    round(&mut t, &[(1, 2, L), (3, 4, D)], &[]);
    round(&mut t, &[(2, 4, L), (1, 3, W)], &[]);
    assert_eq!((points(&t, 1), points(&t, 2)), (1.0, 1.0));
    assert_eq!(order(&t), [4, 2, 1, 3]);
    assert_eq!((value(&t, 2, DE), value(&t, 1, DE)), (1.0, 0.0));
}

#[test]
fn t08_direct_encounter_waits_until_the_tied_have_met() {
    // 1, 2 and 3 on one point each; 1 beat 2, and 3 has met neither.
    let mut t = event(6, 2, &[DE, TieBreakSpec::new(Code::BPG)]);
    round(&mut t, &[(1, 2, W), (4, 3, L), (5, 6, D)], &[]);
    round(&mut t, &[(4, 1, W), (2, 5, W), (6, 3, W)], &[]);
    assert_eq!([points(&t, 1), points(&t, 2), points(&t, 3)], [1.0, 1.0, 1.0]);
    // Black games decide: 3 had two, 1 and 2 one each.
    let tied: Vec<u32> = order(&t).into_iter().filter(|n| *n <= 3).collect();
    assert_eq!(tied, [3, 1, 2]);
}

#[test]
fn art_6_3_a_leader_who_cannot_be_caught_is_first() {
    // 1 beat 2 and 3, who have not met each other.
    let mut t = event(6, 3, &[DE, TieBreakSpec::new(Code::TPN)]);
    round(&mut t, &[(2, 1, L), (3, 4, W), (5, 6, D)], &[]);
    round(&mut t, &[(1, 3, W), (2, 5, W), (4, 6, D)], &[]);
    round(&mut t, &[(4, 1, W), (2, 6, W), (3, 5, W)], &[]);
    assert_eq!([points(&t, 1), points(&t, 2), points(&t, 3)], [2.0, 2.0, 2.0]);
    let tied: Vec<u32> = order(&t).into_iter().filter(|n| *n <= 3).collect();
    assert_eq!(tied, [1, 2, 3]);
    assert_eq!(value(&t, 1, DE), 2.0);
}

#[test]
fn t09_rating_tie_breaks_go_when_someone_is_unrated() {
    let aro = TieBreakSpec::new(Code::ARO);
    let tpr = TieBreakSpec::new(Code::TPR);
    let mut t = event(4, 1, &[aro, BH, tpr]);
    t.players[3].rating = None;
    round(&mut t, &[(1, 4, W), (2, 3, W)], &[]);
    assert_eq!(t.tie_break_list(), vec![BH]);
    assert_eq!(t.dropped_tie_breaks(), vec![aro, tpr]);
    t.ranking.unrated = Some(1000);
    assert_eq!(t.dropped_tie_breaks(), vec![]);
    assert_eq!(value(&t, 1, aro), 1000.0);
}

#[test]
fn t10_drawn_lots_stay_with_the_file() {
    let mut t = event(8, 1, &[WIN]);
    round(&mut t, &[(1, 5, W), (2, 6, W), (3, 7, W), (4, 8, W)], &[]);
    assert!(t.standings().iter().all(|s| s.tied));
    assert_eq!(order(&t), [1, 2, 3, 4, 5, 6, 7, 8]);
    t.draw_lots(1_700_000_000_000, 42);
    let drawn = order(&t);
    assert_ne!(drawn, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert!(t.standings().iter().all(|s| !s.tied));
    let again: Tournament = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert_eq!(order(&again), drawn);
    assert_eq!(again.lots.unwrap().at, 1_700_000_000_000);
    t.undo_lots();
    assert_eq!(order(&t), [1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn players_still_level_may_share_the_place() {
    let mut t = event(4, 1, &[WIN]);
    t.ranking.shared_places = true;
    round(&mut t, &[(1, 3, W), (2, 4, W)], &[]);
    let ranks: Vec<u32> = t.standings().iter().map(|s| s.rank).collect();
    assert_eq!(ranks, [1, 1, 3, 3]);
}

/// The higher seed wins, except that every third game is drawn and every
/// seventh goes to black.
fn play_next(t: &mut Tournament, seed: usize) {
    t.pair_next_round().unwrap();
    let r = t.rounds.len() - 1;
    for b in 0..t.rounds[r].boards.len() {
        let result = match (seed + r * 5 + b) % 7 {
            0 | 3 => D,
            6 => L,
            _ => W,
        };
        t.set_result(r, b, Some(result)).unwrap();
    }
}

#[test]
fn t11_the_table_after_round_3_is_the_table_exported_then() {
    let mut t = event(17, 7, &[BH_C1, BH, SB, DE, WIN, TieBreakSpec::new(Code::FB), TieBreakSpec::new(Code::AOB)]);
    for r in 0..3 {
        play_next(&mut t, r);
    }
    let then = t.standings();
    t.set_absences(2, &[(5, Some(ByeType::Half))], "", false).unwrap();
    play_next(&mut t, 3);
    t.withdraw(4, 5, true).unwrap();
    play_next(&mut t, 4);
    play_next(&mut t, 5);
    t.add_player(Player::named("Late", Some(1500))).unwrap();
    play_next(&mut t, 6);
    assert_eq!(t.standings_after(3), then);
    assert_eq!(t.standings_after(7), t.standings());
}

#[test]
fn t12_a_sum_is_explained_round_by_round() {
    let t = t04(W, W);
    let k = t.tie_break_list().iter().position(|s| *s == SB).unwrap();
    let rounds = t.explain(1, k, 3);
    assert_eq!(rounds.len(), 3);
    assert_eq!(rounds[1].opponent, None);
    assert_eq!((rounds[1].base, rounds[1].value, rounds[1].rule), (1.5, 0.75, Some("16.4.2")));
    assert_eq!(rounds.iter().map(|d| d.value).sum::<f64>(), value(&t, 1, SB));
    let k = t.tie_break_list().iter().position(|s| *s == BH_C1).unwrap();
    assert_eq!(t.explain(1, k, 3).iter().map(|d| d.cut).collect::<Vec<_>>(), [false, true, false]);
}

#[test]
fn t_f5_a_forfeit_dummy_is_capped_at_the_scheduled_opponent() {
    // Art. 16.4.1. 1 wins twice and by forfeit over 4, who scores nothing.
    let mut t = event(4, 3, &[BH, SB]);
    round(&mut t, &[(1, 2, W), (3, 4, W)], &[]);
    round(&mut t, &[(1, 3, W), (2, 4, W)], &[]);
    round(&mut t, &[(1, 4, FW), (2, 3, D)], &[]);
    let (two, three, four) = (points(&t, 2), points(&t, 3), points(&t, 4));
    assert_eq!((points(&t, 1), two, three, four), (3.0, 1.5, 1.5, 0.0));
    // 4's adjusted score is 0, below 1's own 3.
    assert_eq!(value(&t, 1, BH), two + three + four);
    assert_eq!(value(&t, 1, SB), two + three);
}

#[test]
fn t_f5_any_other_missed_round_is_capped_at_draws_in_every_round() {
    // Art. 16.4.2: the allocated bye, for a player on 3 of 3.
    let mut t = event(5, 3, &[BH]);
    round(&mut t, &[(1, 2, W), (3, 4, W)], &[(5, ByeType::Pairing)]);
    round(&mut t, &[(1, 3, W), (2, 5, W)], &[(4, ByeType::Pairing)]);
    round(&mut t, &[(4, 5, D), (2, 3, D)], &[(1, ByeType::Pairing)]);
    assert_eq!(points(&t, 1), 3.0);
    assert_eq!(value(&t, 1, BH), points(&t, 2) + points(&t, 3) + 1.5);
}

#[test]
fn t_c35_a_changed_result_moves_the_table_at_once() {
    let mut t = event(6, 3, &[BH]);
    round(&mut t, &[(1, 4, W), (2, 5, W), (3, 6, D)], &[]);
    round(&mut t, &[(3, 1, D), (6, 2, D), (4, 5, D)], &[]);
    round(&mut t, &[(1, 5, D), (2, 3, D), (4, 6, W)], &[]);
    let ahead = |t: &Tournament| order(t).into_iter().find(|n| *n <= 2).unwrap();
    assert_eq!((ahead(&t), value(&t, 2, BH)), (1, 3.5));
    t.set_result(2, 2, Some(L)).unwrap();
    assert_eq!(value(&t, 2, BH), 4.5);
    // Level on points, the lower rated with the better Buchholz is ahead.
    assert_eq!(points(&t, 1), points(&t, 2));
    assert!(value(&t, 2, BH) > value(&t, 1, BH));
    assert_eq!(ahead(&t), 2);
}

#[test]
fn the_other_tie_breaks_by_hand() {
    let list: Vec<TieBreakSpec> = [
        Code::WIN, Code::WON, Code::BPG, Code::BWG, Code::PS, Code::REP, Code::STD, Code::ARO, Code::TPR, Code::PTP,
    ]
    .into_iter()
    .map(TieBreakSpec::new)
    .collect();
    let mut t = event(6, 3, &list);
    round(&mut t, &[(2, 1, L), (3, 4, D), (5, 6, W)], &[]);
    round(&mut t, &[(1, 3, D), (4, 5, W), (2, 6, W)], &[]);
    round(&mut t, &[(5, 2, D), (6, 3, L)], &[(1, ByeType::Half), (4, ByeType::Zero)]);
    let of = |code| value(&t, 1, TieBreakSpec::new(code));
    // Player 1: won with black, drew with white, then a half-point bye.
    assert_eq!(
        [of(Code::WIN), of(Code::WON), of(Code::BPG), of(Code::BWG), of(Code::PS), of(Code::REP), of(Code::STD)],
        [1.0, 1.0, 1.0, 1.0, 1.0 + 1.5 + 2.0, 2.0, 2.0]
    );
    // Opponents 1990 and 1980; 1½ of 2.
    assert_eq!(of(Code::ARO), 1985.0);
    assert_eq!(of(Code::TPR), 1985.0 + 193.0);
    // PTP: the lowest rating expected to make 1½ against them.
    let perfect = of(Code::PTP);
    assert!((2170.0..2200.0).contains(&perfect), "{perfect}");
    // A player with no points: 800 under the lowest opponent.
    let six = value(&t, 6, TieBreakSpec::new(Code::PTP));
    assert_eq!(six, 1960.0 - 800.0);

    let mut t = event(6, 3, &[]);
    t.set_tie_breaks(
        [BH, TieBreakSpec::with(Code::BH, Modifier::M1), TieBreakSpec::new(Code::AOB), TieBreakSpec::new(Code::KS)]
            .into_iter()
            .chain([TieBreakSpec { limit: -1, ..TieBreakSpec::new(Code::KS) }, TieBreakSpec::new(Code::APRO), TieBreakSpec::new(Code::APPO)])
            .collect(),
    );
    round(&mut t, &[(1, 2, W), (3, 4, D), (5, 6, W)], &[]);
    round(&mut t, &[(3, 1, L), (4, 5, D), (6, 2, D)], &[]);
    round(&mut t, &[(1, 4, D), (2, 3, D), (6, 5, L)], &[]);
    let p: Vec<f64> = (1..=6).map(|n| points(&t, n)).collect();
    assert_eq!(p, [2.5, 1.0, 1.0, 1.5, 2.5, 0.5]);
    let bh = |n: u32| value(&t, n, BH);
    assert_eq!(bh(1), p[1] + p[2] + p[3]);
    assert_eq!(value(&t, 1, TieBreakSpec::with(Code::BH, Modifier::M1)), 1.0);
    let aob = (bh(2) + bh(3) + bh(4)) / 3.0;
    assert!((value(&t, 1, TieBreakSpec::new(Code::AOB)) - aob).abs() < 1e-6);
    // Koya: half of three points is 1½, so only 4 counts; half a point
    // lower, still only 4.
    assert_eq!(value(&t, 1, TieBreakSpec::new(Code::KS)), 0.5);
    assert_eq!(value(&t, 1, TieBreakSpec { limit: -1, ..TieBreakSpec::new(Code::KS) }), 2.5);
}

#[test]
fn fore_buchholz_reads_the_last_round_as_drawn() {
    let fb = TieBreakSpec::new(Code::FB);
    let mut t = event(4, 2, &[BH, fb]);
    round(&mut t, &[(1, 2, W), (3, 4, W)], &[]);
    assert_eq!(value(&t, 1, fb), value(&t, 1, BH));
    round(&mut t, &[(1, 3, W), (2, 4, L)], &[]);
    // 1 met 2 and 3: they have 0 and 1; ½ and 1½ had the round been drawn.
    assert_eq!((value(&t, 1, BH), value(&t, 1, fb)), (1.0, 2.0));
}

fn football() -> Scoring {
    Scoring { win: 6, draw: 2, loss: 0, ..Scoring::default() }
}

/// 1 won, 3 drew and 5 won by forfeit, counted by `scoring`.
fn first_round(scoring: Scoring) -> Tournament {
    let mut t = event(6, 3, &[WIN]);
    t.scoring = scoring;
    round(&mut t, &[(1, 2, W), (3, 4, D), (5, 6, FW)], &[]);
    t
}

#[test]
fn t_s1_three_points_for_a_win() {
    let t = first_round(football());
    assert_eq!([points(&t, 1), points(&t, 3), points(&t, 5)], [3.0, 1.0, 3.0]);
    assert_eq!([points(&t, 2), points(&t, 4), points(&t, 6)], [0.0, 1.0, 0.0]);
    assert_eq!(t.round_points()[0], [3.0]);
}

#[test]
fn t_s2_a_forfeit_win_may_count_less_than_a_win() {
    let t = first_round(Scoring { forfeit_win: Some(2), ..football() });
    assert_eq!([points(&t, 1), points(&t, 5)], [3.0, 1.0]);
}

#[test]
fn t_s3_another_scoring_counts_every_round_again() {
    let mut t = first_round(Scoring::default());
    round(&mut t, &[(1, 3, D), (5, 2, L), (4, 6, W)], &[]);
    assert_eq!([1, 2, 3, 4, 5].map(|n| points(&t, n)), [1.5, 1.0, 1.0, 1.5, 1.0]);
    t.scoring = football();
    assert_eq!([1, 2, 3, 4, 5].map(|n| points(&t, n)), [4.0, 3.0, 2.0, 4.0, 3.0]);
}

#[test]
fn t14_two_thousand_players_over_eleven_rounds() {
    let list = [BH_C1, BH, SB, DE, WIN, TieBreakSpec::new(Code::AOB)];
    let mut t = event(2000, 11, &list);
    for r in 0..11u32 {
        // Not the Dutch system: only the volume of games matters here.
        let games: Vec<(u32, u32, GameResult)> = (0..1000u32)
            .map(|k| {
                let a = (2 * k + r * 2) % 2000 + 1;
                let b = (2 * k + 1 + r * 4) % 2000 + 1;
                (a, b, [W, D, L][((k + r) % 3) as usize])
            })
            .collect();
        round(&mut t, &games, &[]);
    }
    let start = std::time::Instant::now();
    assert_eq!(t.standings().len(), 2000);
    let taken = start.elapsed();
    // The limit holds for the build that ships, which is what CI runs.
    if !cfg!(debug_assertions) {
        assert!(taken.as_millis() <= 200, "{taken:?}");
    }
}

#[test]
fn t11_lots_drawn_later_leave_earlier_tables_alone() {
    let mut t = event(8, 3, &[WIN]);
    round(&mut t, &[(1, 5, W), (2, 6, W), (3, 7, W), (4, 8, W)], &[]);
    let after_1 = t.standings();
    round(&mut t, &[(1, 2, D), (3, 4, D), (5, 6, D), (7, 8, D)], &[]);
    t.draw_lots(1, 42);
    assert!(t.standings().iter().all(|s| !s.tied));
    assert_eq!(t.standings_after(1), after_1);
    // A result changed afterwards: the groups are others, and no lot covers them.
    t.rounds[1].boards[0].result = Some(W);
    assert!(t.standings().iter().any(|s| s.tied));
}

#[test]
fn an_emptied_list_is_not_the_default_one() {
    let mut t = event(4, 1, &[]);
    assert!(!t.tie_break_list().is_empty());
    t.ranking.no_tie_breaks = true;
    assert!(t.tie_break_list().is_empty());
}

/// S03 2.1: the engine groups players by the points the event gives.
#[test]
fn pairing_follows_the_point_system() {
    let mut t = event(8, 5, &[WIN]);
    // After two rounds players 3 and 4 have two draws; 1, 2 and 5 a win and a
    // loss. Level under 1/½/0, not under 3/1/0 (2 points against 3).
    round(&mut t, &[(1, 5, W), (6, 2, W), (3, 7, D), (8, 4, D)], &[]);
    round(&mut t, &[(5, 8, W), (2, 7, W), (4, 3, D), (1, 6, L)], &[]);
    let pairs = |scoring: Scoring| {
        let mut t = t.clone();
        t.scoring = scoring;
        t.pair_next_round().unwrap();
        t.rounds[2].boards.iter().map(|b| (b.white.min(b.black), b.white.max(b.black))).collect::<Vec<_>>()
    };
    let fide = pairs(Scoring::default());
    let football = pairs(Scoring { win: 6, draw: 2, loss: 0, forfeit_win: None, forfeit_loss: None });
    assert_ne!(fide, football);
    let drew_twice_meets_won_once = |&(a, b): &(u32, u32)| [3, 4].contains(&a) && [1, 2, 5].contains(&b) || [1, 2].contains(&a) && [3, 4].contains(&b);
    assert!(fide.iter().any(drew_twice_meets_won_once), "{fide:?}");
    assert!(!football.iter().any(drew_twice_meets_won_once), "{football:?}");
}

fn board(result: GameResult) -> f64 {
    match result {
        W => 3.0,
        D => 1.0,
        _ => 0.0,
    }
}

/// 3 for each win and 1 for each draw, from the boards alone.
fn by_hand(t: &Tournament, number: u32) -> f64 {
    let boards = t.rounds.iter().flat_map(|r| &r.boards);
    boards.filter_map(|b| match (b.result?, b.white == number, b.black == number) {
        (r, true, _) => Some(board(r)),
        (W, _, true) => Some(0.0),
        (L, _, true) => Some(3.0),
        (D, _, true) => Some(1.0),
        _ => None,
    }).sum()
}

#[test]
fn s03_n02_places_given_by_hand_stay_with_the_file_and_the_report() {
    let mut t = fx::fx02_at(9);
    t.tie_breaks = vec![WIN];
    let rows = t.standings();
    let pair = rows.windows(2).find(|w| w[0].tied && (w[0].points, &w[0].values) == (w[1].points, &w[1].values)).expect("two level players");
    let (ahead, behind) = (pair[0].number, pair[1].number);
    t.tie_breaks.push(TieBreakSpec::new(Code::MANUAL));
    // The others who are level with them come after both.
    for p in &mut t.players {
        p.rank_correction = Some(9);
    }
    t.players[behind as usize - 1].rank_correction = Some(1);
    t.players[ahead as usize - 1].rank_correction = Some(2);
    let place = |list: &[u32], n: u32| list.iter().position(|&x| x == n).unwrap();
    let saved: Tournament = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    let list = order(&saved);
    assert_eq!(list, order(&t));
    assert_eq!(place(&list, ahead), place(&list, behind) + 1);
    let report = saved.trf_report(op_core::trf::Version::Trf16, None).unwrap();
    for row in saved.standings() {
        let line = report.lines().find(|l| l.starts_with("001") && l[4..8].trim() == row.number.to_string()).unwrap();
        assert_eq!(line[85..89].trim(), row.rank.to_string(), "{line}");
    }
}

#[test]
fn s03_b03_a_round_scored_3_1_0() {
    let mut t = fx::fx02();
    t.scoring = football();
    t.pair_next_round().unwrap();
    for (i, result) in [[W; 10].as_slice(), &[D; 5], &[L; 5]].concat().into_iter().enumerate() {
        t.set_result(0, i, Some(result)).unwrap();
    }
    for b in &t.rounds[0].boards {
        let expected = match b.result.unwrap() {
            W => (3.0, 0.0),
            D => (1.0, 1.0),
            _ => (0.0, 3.0),
        };
        assert_eq!((points(&t, b.white), points(&t, b.black)), expected);
    }
}

#[test]
fn s03_e03_another_scoring_keeps_the_pairings() {
    let mut t = fx::fx02_at(3);
    let rounds = t.rounds.clone();
    t.scoring = football();
    assert_eq!(t.rounds, rounds);
    for n in 1..=40 {
        assert_eq!(points(&t, n), by_hand(&t, n), "player {n}");
    }
}

#[test]
fn s03_e05_round_6_under_3_1_0_is_the_reference_engines() {
    let mut t = fx::fx02_scored(5, football());
    for n in 1..=40 {
        assert_eq!(points(&t, n), by_hand(&t, n), "player {n}");
    }
    let report = t.trf_report(op_core::trf::Version::Trf26, Some(5)).unwrap().replace("\r\n", "\n");
    t.pair_next_round().unwrap();
    let theirs: std::collections::BTreeSet<_> = op_pairing::reference::pair_trf(&report).unwrap().into_iter().map(|b| (b.white, b.black)).collect();
    let ours: std::collections::BTreeSet<_> = t.rounds[5].boards.iter().map(|b| (b.white, Some(b.black))).collect();
    assert_eq!(ours, theirs);
    // The scoring matters here: 1-½-0 pairs this round otherwise.
    let mut usual = t.clone();
    usual.rounds.pop();
    usual.scoring = Scoring::default();
    usual.pair_next_round().unwrap();
    assert_ne!(usual.rounds[5].boards, t.rounds[5].boards);
}
