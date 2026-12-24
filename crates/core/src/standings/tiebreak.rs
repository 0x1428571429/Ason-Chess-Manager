//! The tie-breaks a list can name, and their modifiers.

use serde::{Deserialize, Deserializer, Serialize};

/// The acronyms of article 5, and the two columns an arbiter fills in by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Code {
    DE,
    WIN,
    WON,
    BPG,
    BWG,
    PS,
    REP,
    STD,
    TPN,
    BH,
    AOB,
    FB,
    SB,
    KS,
    ARO,
    TPR,
    PTP,
    APRO,
    APPO,
    RTNG,
    MANUAL,
    PLAYOFF,
    // For teams: kept in files, counted as nothing until there are teams.
    MPvGP,
    ESB,
    EDE,
    SSSC,
    BC,
    TBR,
    BBE,
}

impl Code {
    pub fn team(self) -> bool {
        matches!(self, Code::MPvGP | Code::ESB | Code::EDE | Code::SSSC | Code::BC | Code::TBR | Code::BBE)
    }

    /// Built on the opponents' ratings or performances (article 10).
    pub fn rated(self) -> bool {
        matches!(self, Code::ARO | Code::TPR | Code::PTP | Code::APRO | Code::APPO | Code::RTNG)
    }

    /// Never in a round robin (article 8).
    pub fn swiss_only(self) -> bool {
        matches!(self, Code::BH | Code::AOB | Code::FB)
    }

    pub fn allows(self, modifier: Modifier) -> bool {
        match self {
            _ if modifier == Modifier::None => true,
            Code::BH | Code::FB => true,
            Code::SB | Code::ARO | Code::PS => modifier == Modifier::C1,
            _ => false,
        }
    }
}

/// Article 14: values left out of a sum.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Modifier {
    #[default]
    #[serde(rename = "NONE")]
    None,
    C1,
    C2,
    M1,
    M2,
}

impl Modifier {
    /// (lowest values cut, highest values cut)
    pub(super) fn cuts(self) -> (usize, usize) {
        match self {
            Modifier::None => (0, 0),
            Modifier::C1 => (1, 0),
            Modifier::C2 => (2, 0),
            Modifier::M1 => (1, 1),
            Modifier::M2 => (2, 2),
        }
    }
}

/// One line of the tie-break list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TieBreakSpec {
    pub code: Code,
    pub modifier: Modifier,
    /// TPN and RTNG: the other way round (articles 7.8 and 10.6).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reverse: bool,
    /// DE: count forfeits as games (article 6.1.1).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub forfeits: bool,
    /// KS: the limit moved up or down, in half points (article 14.5).
    #[serde(skip_serializing_if = "is_zero")]
    pub limit: i8,
}

fn is_zero(n: &i8) -> bool {
    *n == 0
}

impl TieBreakSpec {
    pub const fn new(code: Code) -> Self {
        TieBreakSpec { code, modifier: Modifier::None, reverse: false, forfeits: false, limit: 0 }
    }

    pub const fn with(code: Code, modifier: Modifier) -> Self {
        TieBreakSpec { modifier, ..Self::new(code) }
    }

    /// As it is written in a report: BH-C1.
    pub fn label(&self) -> String {
        match self.modifier {
            Modifier::None => format!("{:?}", self.code),
            modifier => format!("{:?}-{modifier:?}", self.code),
        }
    }

    /// Without the parts its code has no use for.
    pub(super) fn normal(mut self) -> Self {
        if !self.code.allows(self.modifier) {
            self.modifier = Modifier::None;
        }
        self.reverse &= matches!(self.code, Code::TPN | Code::RTNG);
        self.forfeits &= self.code == Code::DE;
        if self.code != Code::KS {
            self.limit = 0;
        }
        self
    }
}

/// Files made before the list had modifiers named each tie-break in one word.
impl<'de> Deserialize<'de> for TieBreakSpec {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        enum Old {
            Buchholz,
            BuchholzCut1,
            SonnebornBerger,
            DirectEncounter,
            Wins,
            GamesWon,
            GamesWithBlack,
            WinsWithBlack,
            Progressive,
            Koya,
            AverageOpponentRating,
            Performance,
        }
        #[derive(Deserialize)]
        struct New {
            code: Code,
            #[serde(default)]
            modifier: Modifier,
            #[serde(default)]
            reverse: bool,
            #[serde(default)]
            forfeits: bool,
            #[serde(default)]
            limit: i8,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Saved {
            Old(Old),
            New(New),
        }
        Ok(match Saved::deserialize(from)? {
            Saved::Old(old) => match old {
                Old::Buchholz => Self::new(Code::BH),
                Old::BuchholzCut1 => Self::with(Code::BH, Modifier::C1),
                Old::SonnebornBerger => Self::new(Code::SB),
                Old::DirectEncounter => Self::new(Code::DE),
                Old::Wins => Self::new(Code::WIN),
                Old::GamesWon => Self::new(Code::WON),
                Old::GamesWithBlack => Self::new(Code::BPG),
                Old::WinsWithBlack => Self::new(Code::BWG),
                Old::Progressive => Self::new(Code::PS),
                Old::Koya => Self::new(Code::KS),
                Old::AverageOpponentRating => Self::new(Code::ARO),
                Old::Performance => Self::new(Code::TPR),
            },
            Saved::New(n) => TieBreakSpec {
                code: n.code,
                modifier: n.modifier,
                reverse: n.reverse,
                forfeits: n.forfeits,
                limit: n.limit,
            },
        })
    }
}
