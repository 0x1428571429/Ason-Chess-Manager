//! What each federation asks for. The file is data/federations.json; a newer
//! one can be fetched without a new version of the program (S22 T-F21).

use serde::{Deserialize, Serialize};

use super::Deadline;

const SHIPPED: &str = include_str!("../../data/federations.json");

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub code: String,
    pub name: String,
    /// Player fields a report needs: nationalId, birth, sex, club, fideId.
    pub required: Vec<String>,
    /// Those without which no file is made at all.
    pub blocking: Vec<String>,
    /// "ascii" for names in plain letters only; otherwise Latin with accents.
    pub charset: String,
    /// US Chess's own limits.
    pub uscf: bool,
    pub deadline: Option<Deadline>,
    /// A file made here has been accepted by the federation.
    pub verified: bool,
    /// The prefix of numbers given to players without an ID, where the
    /// federation's rule for that is verified.
    pub placeholder: Option<String>,
    /// Where its rating list is downloaded.
    pub list_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub profiles: Vec<Profile>,
}

impl Config {
    /// The fetched file if it reads, else the shipped one.
    pub fn load(fetched: &str) -> Config {
        let read = |text: &str| serde_json::from_str::<Config>(text).ok().filter(|c| !c.profiles.is_empty());
        read(fetched).or_else(|| read(SHIPPED)).unwrap_or_default()
    }

    pub fn profile(&self, code: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.code == code)
    }
}
