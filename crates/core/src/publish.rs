//! What leaves the arbiter's computer: the live data, the results page that
//! can be put on any web host, and the name cards for the tables.

use serde_json::{json, Value};

use crate::trf::Version;
use crate::Tournament;

/// Shows `data.json` while shared on the local network, or what is written
/// into it when saved as a file.
/// Built from `app/pages/results` by `bun run pages`.
pub const RESULTS_PAGE: &str = include_str!("results.html");
/// Where a saved page carries its results.
const DATA_SLOT: &str = r#"<script id="published" type="application/json"></script>"#;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A file name from an event's name and an ending: ".json" is added after a
/// dot, "_TRF16.txt" as it is. What file systems refuse becomes "_".
pub fn file_name(name: &str, ending: &str) -> String {
    let safe: String = name.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    let dot = if ending.starts_with('_') { "" } else { "." };
    format!("{safe}{dot}{ending}")
}

impl Tournament {
    /// Fields are listed one by one, so that a new field of a player (a birth
    /// date, a club, a payment) is never published by accident.
    pub fn published(&self) -> Value {
        let mut rounds = self.published_rounds();
        if self.desk.public_explanations {
            for n in 1..=self.rounds.len() {
                if let Some(why) = self.public_why(n as u32) {
                    rounds[n - 1]["why"] = why;
                }
            }
        }
        json!({
            "format": "open-pairing.share",
            "version": 2,
            "name": self.name,
            "info": {
                "organizer": self.info.organizer, "city": self.info.city, "federation": self.info.federation,
                "startDate": self.info.start_date, "endDate": self.info.end_date, "timeControl": self.info.time_control, "prizes": self.info.prizes,
            },
            "roundsPlanned": self.rounds_planned,
            "cancelled": self.cancelled,
            "players": self.players.iter().enumerate().map(|(i, p)| json!({
                "number": i + 1, "name": p.name, "title": p.title, "rating": p.rating,
                "federation": p.federation, "fideId": p.fide_id,
            })).collect::<Vec<_>>(),
            "rounds": rounds,
            "standings": self.standings(),
            "tieBreaks": self.tie_break_list().iter().map(|s| s.label()).collect::<Vec<_>>(),
        })
    }

    /// The results as one file that needs no server: every round and the standings.
    pub fn results_page(&self) -> String {
        // "<" is written as an escape so that no name can end the script.
        let data = self.published().to_string().replace('<', "\\u003c");
        RESULTS_PAGE.replacen(DATA_SLOT, &DATA_SLOT.replace("></", &format!(">{data}</")), 1)
    }

    /// One name card per player, two to an A4 sheet, each folded once.
    pub fn name_cards(&self) -> String {
        let cards: String = self
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                format!(
                    "<section><b>{}</b><p>{} {}</p><small>{}</small></section>",
                    i + 1,
                    escape(&p.title),
                    escape(&p.name),
                    escape(&[p.federation.as_str(), p.club.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ")),
                )
            })
            .collect();
        format!(
            "<!doctype html><meta charset=\"utf-8\"><title>{}</title><style>@page{{size:A4;margin:0}}\
             body{{margin:0;font-family:system-ui,sans-serif;text-align:center}}\
             section{{height:148.5mm;box-sizing:border-box;padding:40mm 15mm 0;border-bottom:1px dashed #999;break-inside:avoid;position:relative}}\
             b{{position:absolute;top:10mm;left:12mm;font-size:28pt;color:#777}}p{{font-size:38pt;font-weight:700;margin:0}}\
             small{{font-size:18pt;color:#555}}</style>{cards}",
            escape(&self.name)
        )
    }

    /// The text of a file to save, and what the file name ends in.
    pub fn export(&self, kind: &str) -> Result<(String, &'static str), crate::Error> {
        // A report has no code for a game that is not over.
        if kind == "trf" && self.adjourned() {
            return Err(crate::Error::Adjourned);
        }
        // "trf16" and "trf26" are the reports to hand in; "trf16@5" stops after
        // round 5.
        let (report, upto) = kind.split_once('@').map_or((kind, None), |(k, n)| (k, n.parse().ok()));
        match report {
            "trf16" => return Ok((self.trf_report(Version::Trf16, upto)?, "_TRF16.txt")),
            "trf26" => return Ok((self.trf_report(Version::Trf26, upto)?, "_TRF26.txt")),
            _ => {}
        }
        Ok(match kind {
            "trf" => (self.trf(), "trf"),
            // "pgn" or "pgn:3" for one round, then "+forfeits" and "+tags".
            k if k == "pgn" || k.starts_with("pgn:") || k.starts_with("pgn+") => {
                let mut parts = k.split('+');
                let round = parts.next().and_then(|p| p.strip_prefix("pgn:")).and_then(|n| n.parse::<usize>().ok()).and_then(|n| n.checked_sub(1));
                let flags: Vec<&str> = parts.collect();
                (self.pgn(round, flags.contains(&"forfeits"), flags.contains(&"tags")), "pgn")
            }
            "players" => (self.players_csv(), "players.csv"),
            "standings" => (self.standings_csv(), "standings.csv"),
            "page" => (self.results_page(), "results.html"),
            "cards" => (self.name_cards(), "cards.html"),
            "diagnostics" => (self.diagnostics(), "_diagnostics.txt"),
            // The codes of the assistant arbiters are passwords: not in a file.
            _ => (Tournament { phone: Default::default(), ..self.clone() }.json().unwrap_or_default(), "json"),
        })
    }

    /// After check-in and before the first round: whoever is not there misses
    /// round 1 with no points. Nothing happens while nobody has been checked in.
    pub fn bench_absent(&mut self) -> Result<(), crate::Error> {
        if !self.rounds.is_empty() {
            return Err(crate::Error::AlreadyStarted);
        }
        if self.players.iter().any(|p| p.present) {
            for player in &mut self.players {
                if player.present {
                    player.requested.remove(&1);
                } else {
                    player.requested.insert(1, crate::ByeType::Zero);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Error, Player, System, Tournament};

    #[test]
    fn the_saved_page_carries_results_and_nothing_private() {
        let mut t = Tournament::new("Open", System::Swiss, 3);
        let a = Player { contact: "secret@example.com".into(), birth: "2015".into(), ..Player::named("</script><b>", None) };
        t.add_players(vec![a, Player::named("B", None)]).unwrap();
        let page = t.results_page();
        assert!(page.contains(r#"<script id="published" type="application/json">{"#) && !page.contains("</script><b>"));
        assert!(!page.contains("secret@") && !page.contains("2015"));
        assert!(t.name_cards().contains("&lt;/script&gt;"));
    }

    #[test]
    fn those_not_checked_in_sit_out() {
        let mut t = Tournament::new("Open", System::Swiss, 3);
        t.add_players(vec![Player::named("A", None), Player::named("B", None), Player::named("C", None)]).unwrap();
        t.bench_absent().unwrap();
        assert!(t.players.iter().all(|p| p.requested.is_empty()));
        t.players[0].present = true;
        t.players[1].present = true;
        t.bench_absent().unwrap();
        assert_eq!(t.players.iter().filter(|p| p.requested.contains_key(&1)).count(), 1);
        t.pair_next_round().unwrap();
        assert_eq!(t.bench_absent(), Err(Error::AlreadyStarted));
    }

    #[test]
    fn refusals_have_the_names_the_form_page_knows() {
        assert_eq!(Error::MissingField.code(), "missingField");
        assert_eq!(Error::Duplicate.code(), "duplicate");
        assert_eq!(Error::Full.code(), "full");
    }
}
