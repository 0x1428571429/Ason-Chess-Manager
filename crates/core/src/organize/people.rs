//! When two entries are one person (S11 sections 4 and 5).

use crate::reports::birth_year;
use crate::{latin_name, Player};

/// The words of a name, so that "Li, Wei" is "Li Wei".
fn words(name: &str) -> Vec<String> {
    let mut words: Vec<String> = name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect();
    words.sort();
    words
}

/// Whether two names are one, the Latin spelling of a Chinese name included.
pub fn same_name(a: &str, b: &str) -> bool {
    let (a_words, b_words) = (words(a), words(b));
    a_words == b_words
        || latin_name(a).is_some_and(|l| words(&l) == b_words)
        || latin_name(b).is_some_and(|l| words(&l) == a_words)
}

pub fn same_name_and_year(a: &Player, b: &Player) -> bool {
    words(&a.name) == words(&b.name) && birth_year(&a.birth) == birth_year(&b.birth)
}
