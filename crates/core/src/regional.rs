//! China scenarios (S33): the two spellings of a name, grades, and the game
//! played.

use serde::{Deserialize, Serialize};

use crate::pinyin::{latin_name, readings, spell};
use crate::{Player, Tournament};

/// The game the event is played in. Xiangqi and Go only change the words used
/// for the two sides until their rules have been checked against the texts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Discipline {
    #[default]
    Chess,
    Xiangqi,
    Go,
}

impl Discipline {
    pub fn is_chess(&self) -> bool {
        *self == Discipline::Chess
    }
}

/// A character of an automatic spelling that can be read more than one way.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinyinDoubt {
    pub hanzi: String,
    pub readings: Vec<String>,
    /// The reading picked, sent back to be spelt.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub chosen: String,
}

pub(crate) fn has_chinese(text: &str) -> bool {
    text.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c) || ('\u{20000}'..='\u{3134f}').contains(&c))
}

impl Player {
    /// The Chinese name: the one typed for it, else the name if it is Chinese.
    pub fn chinese_name(&self) -> &str {
        match () {
            () if !self.local_name.trim().is_empty() => self.local_name.trim(),
            () if has_chinese(&self.name) => &self.name,
            () => "",
        }
    }

    /// The Latin spelling: the one kept, else the name if it is in Latin letters.
    pub fn latin_spelling(&self) -> &str {
        match () {
            () if !self.latin_name.trim().is_empty() => self.latin_name.trim(),
            () if !has_chinese(&self.name) => &self.name,
            () => "",
        }
    }

    /// The name as a reader sees it (S33 1.2): "local" is the Chinese name,
    /// "latin" the Latin one, "both" the two side by side; anything else is the
    /// name as entered.
    pub fn shown_name(&self, style: &str) -> String {
        let (local, latin) = (self.chinese_name(), self.latin_spelling());
        let first = |a: &str, b: &str| [a, b, &self.name].into_iter().find(|n| !n.is_empty()).unwrap_or_default().to_owned();
        match style {
            "local" => first(local, latin),
            "latin" => first(latin, local),
            "both" if !local.is_empty() && !latin.is_empty() => format!("{local}（{latin}）"),
            "both" => first(local, latin),
            _ => self.name.clone(),
        }
    }

    /// Spells the Chinese name in Latin letters and notes what needs a second
    /// look. A spelling a FIDE player already has is the FIDE list's (S08), and
    /// one typed by hand stays.
    pub(crate) fn spell_latin(&mut self) {
        if !self.latin_name.trim().is_empty() && (self.fide_id.is_some() || self.latin_source == "manual") {
            return;
        }
        let local = self.chinese_name().to_owned();
        let Some(latin) = latin_name(&local) else { return };
        self.latin_doubt = readings(&local)
            .into_iter()
            .map(|(hanzi, readings)| PinyinDoubt { hanzi: hanzi.to_string(), readings, chosen: String::new() })
            .collect();
        self.latin_name = latin;
        self.latin_source = "auto".into();
    }

    /// Takes in what was changed by hand: a reading picked, a spelling typed,
    /// or a Chinese name that an automatic spelling has to follow.
    pub(crate) fn settle_latin(&mut self, was: &Player) {
        if self.latin_doubt.iter().any(|d| !d.chosen.is_empty()) {
            let picked: Vec<(char, &str)> =
                self.latin_doubt.iter().filter(|d| !d.chosen.is_empty()).filter_map(|d| Some((d.hanzi.chars().next()?, d.chosen.as_str()))).collect();
            if let Some(latin) = spell(self.chinese_name(), &picked) {
                self.latin_name = latin;
            }
            self.latin_doubt.retain(|d| d.chosen.is_empty());
            if self.latin_doubt.is_empty() {
                self.latin_source = "manual".into();
            }
        } else if self.latin_name != was.latin_name {
            self.latin_source = if self.latin_name.is_empty() { String::new() } else { "manual".into() };
            self.latin_doubt.clear();
        } else if self.chinese_name() != was.chinese_name() && self.latin_source == "auto" {
            self.latin_name.clear();
            self.latin_source.clear();
            self.latin_doubt.clear();
            self.spell_latin();
        }
    }
}

impl Tournament {
    /// The event with every name written the way a print-out or page asks.
    pub(crate) fn with_names(&self, style: &str) -> Tournament {
        let mut t = self.clone();
        for p in &mut t.players {
            p.name = p.shown_name(style);
        }
        t
    }
}
