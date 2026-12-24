//! S03 T13: the FIDE C.07 tie-break exercises 1 to 33, against the official
//! answers. Exercises 34 to 49 are about teams, which there are none of yet.
//! Source: https://arbiters.fide.com/wp-content/uploads/2024/04/C.07-2023-Tiebreak-exercises.pdf
//!
//! The answers follow C.07-2023, where the dummy opponent of an unplayed round
//! has the player's own score (so does 16.4 up to 28 February 2026). C.07 of
//! 1 March 2026 caps it: 16.4.1 (forfeits: not above the scheduled opponent's
//! adjusted score) and 16.4.2 (other rounds: not above a draw times the rounds).
//! `SCORES` keeps the official answers; `SINCE_16_4` has those that change.

mod fx;

use op_core::{Code, Modifier, TieBreakSpec, Tournament};

use fx::fide::{nine_rounds, round_robin, swiss};

fn spec(code: Code) -> TieBreakSpec {
    TieBreakSpec::new(code)
}

fn cut(code: Code) -> TieBreakSpec {
    TieBreakSpec::with(code, Modifier::C1)
}

/// The tie-break of every player, by number.
fn values(mut t: Tournament, spec: TieBreakSpec) -> Vec<f64> {
    t.tie_breaks = vec![spec];
    let mut rows = t.standings();
    rows.sort_by_key(|row| row.number);
    rows.iter().map(|row| row.values[0]).collect()
}

/// (player, BH, BH-C1, AOB, FB, SB, SB-C1): exercises 1 to 13.
const SCORES: [(u32, [f64; 6]); 16] = [
    (1, [12.5, 11.0, 12.60, 13.5, 8.00, 7.25]),
    (2, [13.0, 12.0, 13.60, 13.5, 9.50, 8.50]),
    (3, [15.5, 13.0, 13.40, 15.0, 10.50, 9.25]),
    (4, [15.0, 11.5, 13.38, 15.5, 9.75, 8.00]),
    (5, [8.5, 7.5, 13.40, 10.0, 4.25, 3.25]),
    (6, [12.0, 11.0, 13.25, 12.0, 6.50, 5.50]),
    (7, [14.5, 12.5, 11.90, 13.5, 3.25, 1.25]),
    (8, [13.5, 12.0, 13.00, 12.5, 5.25, 3.75]),
    (9, [9.0, 7.5, 12.75, 9.5, 2.25, 2.25]),
    (10, [13.0, 11.5, 10.90, 12.5, 1.50, 0.00]),
    (11, [13.5, 12.0, 12.75, 12.5, 5.75, 4.25]),
    (12, [11.5, 9.5, 15.00, 11.5, 4.00, 4.00]),
    (13, [14.0, 12.0, 12.10, 13.5, 4.25, 4.25]),
    (14, [11.0, 9.0, 13.17, 10.5, 4.50, 3.00]),
    (15, [12.0, 11.0, 12.20, 12.0, 3.50, 2.50]),
    (16, [12.5, 11.0, 13.30, 13.5, 7.25, 5.75]),
];

/// (column of `SCORES`, player, value under the current article 16.4).
/// #4 (half-point bye, 3.5) and #6 (allocated bye, 3.0) are capped at 2.5 by
/// 16.4.2; the forfeit win of #11 at the 1.5 of #9 by 16.4.1; in FB the forfeit
/// win of #12 at the 1.5 which #14 has with a drawn last round. BH thus drops
/// by 1.0 for #4, 0.5 for #6 and 1.0 for #11, and AOB by the sum of the drops
/// of the opponents met over the board, divided by their number.
const SINCE_16_4: [(usize, u32, f64); 24] = [
    (0, 4, 14.0), (0, 6, 11.5), (0, 11, 12.5),
    // BH-C1 of #4 stays 11.5: the cut takes the capped bye itself (16.5).
    (1, 6, 10.5), (1, 11, 11.0),
    (2, 1, 12.40), (2, 3, 12.90), (2, 5, 13.20), (2, 7, 11.70), (2, 8, 12.90),
    (2, 10, 10.80), (2, 12, 14.00), (2, 13, 11.90), (2, 14, 13.00), (2, 16, 13.10),
    (3, 4, 14.5), (3, 11, 12.0), (3, 12, 11.0),
    (4, 4, 9.25), (4, 6, 6.00), (4, 11, 4.75),
    // SB-C1 of #4: the bye is now below the least value, 1.5, which goes.
    (5, 4, 7.75), (5, 6, 5.00), (5, 11, 3.25),
];

/// (player, ARO, ARO-C1, TPR, APRO, PTP, APPO): exercises 17 to 22.
/// #12 played one game, so the sheet calls its ARO-C1 undefined: the 0 here
/// is not an answer and is not checked.
const RATINGS: [(u32, [u32; 6]); 16] = [
    (1, [1820, 1900, 1969, 1789, 2029, 1769]),
    (2, [1880, 1988, 2120, 1856, 2216, 1852]),
    (3, [1940, 2000, 2089, 1904, 2112, 1934]),
    (4, [1888, 1983, 2081, 1772, 2168, 1784]),
    (5, [1690, 1738, 1690, 1719, 1689, 1676]),
    (6, [1813, 1900, 1813, 1846, 1810, 1836]),
    (7, [1760, 1838, 1611, 1869, 1531, 1890]),
    (8, [1730, 1800, 1730, 1915, 1715, 1924]),
    (9, [1975, 2200, 1175, 1805, 950, 1802]),
    (10, [1880, 1975, 1640, 1717, 1575, 1687]),
    (11, [1863, 2000, 1776, 1840, 1763, 1836]),
    (12, [2050, 0, 1250, 2081, 1250, 2168]),
    (13, [1930, 2025, 1781, 1879, 1744, 1909]),
    (14, [1800, 1900, 1925, 1775, 1942, 1756]),
    (15, [1860, 1963, 1788, 1776, 1768, 1767]),
    (16, [1820, 1900, 1969, 1805, 2013, 1799]),
];

/// (player, WIN, WON, BPG, BWG, GE, PS, PS-C1): exercises 27 to 33.
const RECORD: [(u32, [f64; 7]); 16] = [
    (1, [2.0, 2.0, 2.0, 1.0, 5.0, 11.0, 10.0]),
    (2, [3.0, 3.0, 3.0, 1.0, 5.0, 13.0, 12.0]),
    (3, [2.0, 2.0, 2.0, 1.0, 5.0, 11.0, 10.5]),
    (4, [2.0, 2.0, 2.0, 1.0, 4.0, 11.5, 10.5]),
    (5, [2.0, 2.0, 2.0, 0.0, 5.0, 5.0, 5.0]),
    (6, [3.0, 2.0, 2.0, 1.0, 5.0, 6.0, 6.0]),
    (7, [1.0, 1.0, 3.0, 0.0, 5.0, 6.0, 5.0]),
    (8, [2.0, 2.0, 2.0, 0.0, 5.0, 8.5, 8.0]),
    (9, [1.0, 0.0, 1.0, 0.0, 3.0, 2.5, 2.5]),
    (10, [1.0, 1.0, 3.0, 1.0, 5.0, 4.0, 4.0]),
    (11, [2.0, 1.0, 2.0, 0.0, 5.0, 5.5, 5.0]),
    (12, [2.0, 0.0, 0.0, 0.0, 3.0, 7.0, 7.0]),
    (13, [1.0, 1.0, 3.0, 1.0, 5.0, 7.0, 6.0]),
    (14, [2.0, 2.0, 2.0, 1.0, 3.0, 6.0, 5.0]),
    (15, [2.0, 2.0, 3.0, 1.0, 5.0, 7.0, 7.0]),
    (16, [3.0, 3.0, 2.0, 1.0, 5.0, 10.5, 10.0]),
];

#[test]
fn t13_exercises_1_to_13_scores_of_opponents() {
    let specs = [spec(Code::BH), cut(Code::BH), spec(Code::AOB), spec(Code::FB), spec(Code::SB), cut(Code::SB)];
    let mut wrong = Vec::new();
    for (column, spec) in specs.into_iter().enumerate() {
        // The sheet gives AOB to two decimals.
        let near = if spec.code == Code::AOB { 0.0051 } else { 1e-9 };
        for ((number, official), ours) in SCORES.iter().zip(values(swiss(), spec)) {
            let since = SINCE_16_4.iter().find(|cell| (cell.0, cell.1) == (column, *number));
            let expected = since.map_or(official[column], |cell| cell.2);
            if (expected - ours).abs() >= near {
                wrong.push(format!("{} #{number}: expected {expected}, ours {ours}", spec.label()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn t13_exercises_14_to_16_round_robin() {
    let of = |spec| values(round_robin(), spec);
    assert_eq!(of(spec(Code::SB)), [9.25, 6.25, 6.25, 4.25, 3.25, 2.25]);
    assert_eq!(of(cut(Code::SB)), [9.25, 4.75, 4.75, 4.25, 3.25, 1.50]);
    assert_eq!(of(spec(Code::KS)), [2.0, 0.5, 0.5, 1.0, 0.5, 0.0]);
    // Exercise 16: no limit breaks the tie of #2 and #3.
    for limit in -5..=5 {
        let ks = of(TieBreakSpec { limit, ..spec(Code::KS) });
        assert_eq!(ks[1], ks[2], "limit {limit}");
    }
}

#[test]
fn t13_exercises_17_to_22_ratings() {
    let specs = [spec(Code::ARO), cut(Code::ARO), spec(Code::TPR), spec(Code::APRO), spec(Code::PTP), spec(Code::APPO)];
    for (column, spec) in specs.into_iter().enumerate() {
        for ((number, official), ours) in RATINGS.iter().zip(values(swiss(), spec)) {
            if (spec.code, spec.modifier, *number) == (Code::ARO, Modifier::C1, 12) {
                continue;
            }
            assert_eq!(ours, f64::from(official[column]), "{} #{number}", spec.label());
        }
    }
}

#[test]
fn t13_exercises_27_to_33_own_record() {
    let specs = [
        spec(Code::WIN),
        spec(Code::WON),
        spec(Code::BPG),
        spec(Code::BWG),
        spec(Code::REP),
        spec(Code::PS),
        cut(Code::PS),
    ];
    for (column, spec) in specs.into_iter().enumerate() {
        for ((number, official), ours) in RECORD.iter().zip(values(swiss(), spec)) {
            assert_eq!(ours, official[column], "{} #{number}", spec.label());
        }
    }
}

/// The tied players in the order direct encounter leaves them, those it cannot
/// separate together.
fn direct(mut t: Tournament, tied: &[u32]) -> Vec<Vec<u32>> {
    t.tie_breaks = vec![spec(Code::DE)];
    t.ranking.shared_places = true;
    let mut out: Vec<(u32, Vec<u32>)> = Vec::new();
    for row in t.standings().into_iter().filter(|row| tied.contains(&row.number)) {
        match out.last_mut() {
            Some((rank, group)) if *rank == row.rank => group.push(row.number),
            _ => out.push((row.rank, vec![row.number])),
        }
    }
    out.into_iter().map(|(_, group)| group).collect()
}

#[test]
fn t13_exercises_23_to_26_direct_encounter() {
    // 23 and 24: nothing is broken, in any group.
    for group in [vec![1, 3, 4, 16], vec![5, 8, 11], vec![12, 14, 15], vec![7, 9, 13]] {
        assert_eq!(direct(swiss(), &group), [group.clone()]);
    }
    // 25: #6 is first whatever the missing games bring, then #1 and #4.
    assert_eq!(direct(nine_rounds(), &[1, 2, 4, 6]), [vec![6], vec![1, 4], vec![2]]);
    for group in [vec![7, 8, 16], vec![5, 10, 14, 15], vec![9, 12]] {
        assert_eq!(direct(nine_rounds(), &group), [group.clone()]);
    }
    // 26: the round robin, where everybody met.
    assert_eq!(direct(round_robin(), &[1, 2, 3]), [vec![1], vec![2, 3]]);
    assert_eq!(direct(round_robin(), &[4, 5, 6]), [vec![6], vec![5], vec![4]]);
}
