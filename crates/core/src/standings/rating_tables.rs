//! The tables of the FIDE Rating Regulations.

use std::cmp::Ordering;

/// FIDE Rating Regulations, table 8.1.1: fractional score to rating difference.
pub(crate) fn rating_difference(fraction: f64) -> f64 {
    const DP: [u16; 51] = [
        0, 7, 14, 21, 29, 36, 43, 50, 57, 65, 72, 80, 87, 95, 102, 110, 117, 125, 133, 141, 149, 158, 166, 175, 184,
        193, 202, 211, 220, 230, 240, 251, 262, 273, 284, 296, 309, 322, 336, 351, 366, 383, 401, 422, 444, 470,
        501, 538, 589, 677, 800,
    ];
    let percent = (fraction * 100.0).round() as i32;
    let difference = f64::from(DP[(percent - 50).unsigned_abs().min(50) as usize]);
    match percent.cmp(&50) {
        Ordering::Less => -difference,
        _ => difference,
    }
}

/// Table 8.1.2: the expected score, in hundredths, at a difference in rating.
pub(super) fn probability(difference: i64) -> i64 {
    /// The largest difference giving 0.50, 0.51 and so on to 0.99.
    const UPTO: [i64; 50] = [
        3, 10, 17, 25, 32, 39, 46, 53, 61, 68, 76, 83, 91, 98, 106, 113, 121, 129, 137, 145, 153, 162, 170, 179, 188,
        197, 206, 215, 225, 235, 245, 256, 267, 278, 290, 302, 315, 328, 344, 357, 374, 391, 411, 432, 456, 484, 517,
        559, 619, 735,
    ];
    let higher = 50 + UPTO.partition_point(|&upto| upto < difference.abs()) as i64;
    if difference < 0 {
        100 - higher
    } else {
        higher
    }
}
