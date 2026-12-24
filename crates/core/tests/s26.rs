//! S26, the cycle of a round: what each round's state is and what moves it.

mod fx;

use fx::{fx02_at, fx02_at_plus};
use op_core::trf::{read, Version};
use op_core::{Error, GameResult, PublishedBy, RoundState, System, Tournament};

/// Eight invented players with round 1 paired.
fn drafted() -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, 3);
    t.add_players((1..=8).map(|i| op_core::Player::named(&format!("Player {i}"), Some(2000 - i))).collect()).unwrap();
    t.pair_next_round().unwrap();
    t
}

fn finish(t: &mut Tournament, round: usize) {
    for board in 0..t.rounds[round].boards.len() {
        t.set_result(round, board, Some(GameResult::WhiteWins)).unwrap();
    }
}

#[test]
fn s26_t02_a_paired_round_is_a_draft_until_its_list_is_printed() {
    let mut t = drafted();
    assert_eq!(t.round_state(1), RoundState::Draft);
    assert_eq!(t.round_state(2), RoundState::NotPaired);
    t.mark_printed(&[1]);
    assert_eq!(t.round_state(1), RoundState::Published);
    assert_eq!(t.desk.publication[&1].how, PublishedBy::Print);
    assert!(t.stamp_publications(5));
    assert_eq!(t.desk.publication[&1].at, 5);
    // A later print does not move the time.
    t.mark_printed(&[1]);
    assert!(!t.stamp_publications(9));
    assert_eq!(t.desk.publication[&1].at, 5);
}

#[test]
fn s26_t03_the_first_result_publishes_the_round() {
    let mut t = drafted();
    t.set_result(0, 0, Some(GameResult::Draw)).unwrap();
    assert_eq!(t.round_state(1), RoundState::Published);
    assert_eq!(t.desk.publication[&1].how, PublishedBy::Results);
}

#[test]
fn s26_t04_all_results_complete_a_round_and_clearing_one_leaves_it_published() {
    let mut t = drafted();
    finish(&mut t, 0);
    assert_eq!(t.round_state(1), RoundState::Complete);
    t.set_result(0, 1, None).unwrap();
    assert_eq!(t.round_state(1), RoundState::Published);
}

#[test]
fn s26_t05_a_draft_waiting_for_review_cannot_be_published() {
    let mut t = drafted();
    t.set_round_options(true, false);
    assert_eq!(t.publish_round(1), Err(Error::NeedReview));
    t.mark_printed(&[1]);
    t.set_result(0, 0, Some(GameResult::Draw)).unwrap();
    assert_eq!(t.round_state(1), RoundState::Draft);
    t.review_round(1).unwrap();
    assert_eq!(t.round_state(1), RoundState::Reviewed);
    t.publish_round(1).unwrap();
    assert_eq!(t.round_state(1), RoundState::Published);
}

#[test]
fn s26_t05_deleting_the_round_forgets_its_review() {
    let mut t = drafted();
    t.set_round_options(true, false);
    t.review_round(1).unwrap();
    t.delete_last_round();
    t.pair_next_round().unwrap();
    assert_eq!(t.round_state(1), RoundState::Draft);
}

/// The cell of a game of the last round that is still to be played.
fn pending(t: &Tournament, number: u32) -> String {
    let round = t.rounds.last().unwrap();
    let game = round.boards.iter().find_map(|b| match number {
        n if n == b.white => Some((b.black, 'w')),
        n if n == b.black => Some((b.white, 'b')),
        _ => None,
    });
    game.map_or_else(|| "  0000 - Z".into(), |(opponent, colour)| format!("  {opponent:>4} {colour}  "))
}

#[test]
fn s26_t07_an_imported_report_has_complete_and_published_rounds() {
    let source = fx02_at_plus(5);
    assert_eq!(source.rounds.len(), 6);
    // Our own report stops at the last round with results, so the pairing of
    // round 6 is written the way other programs do it: an empty result.
    let mut report = String::new();
    for line in source.trf_report(Version::Trf16, None).unwrap().lines() {
        report.push_str(line);
        if let Some(number) = line.strip_prefix("001 ").and_then(|l| l[..4].trim().parse::<u32>().ok()) {
            report.push_str(&pending(&source, number));
        }
        report.push('\n');
    }
    let t = read(&report, None).unwrap().tournament;
    let mut expected = vec![RoundState::Complete; 5];
    expected.push(RoundState::Published);
    assert_eq!(t.round_states(), expected);
    assert!(t.desk.publication.keys().copied().eq(1..=6));
    assert_eq!(t.round_state(7), RoundState::NotPaired);
    assert_eq!(fx02_at(5).round_states().len(), 5);
}
