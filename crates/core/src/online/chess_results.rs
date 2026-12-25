//! chess-results (S17, 12-24): only a file to hand in by hand. Uploading from
//! the program waits for chess-results' written leave, so there is none here.
//! The layout of the file is our own until a file chess-results has accepted
//! is at hand to copy (T-C-136).

use std::fmt::Write;

use crate::{Error, Tournament};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The number in a link such as "https://chess-results.com/tnr123456.aspx", or
/// the number itself.
pub fn number_in(text: &str) -> String {
    let after = text.to_ascii_lowercase().find("tnr").map_or(0, |at| at + 3);
    text[after..].trim().chars().take_while(char::is_ascii_digit).collect()
}

impl Tournament {
    /// Attributes chess-results cannot show the event's rating without.
    pub fn chess_results_missing(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self.office.fide_event.trim().is_empty() && self.office.rated_fide == Some(true) {
            missing.push("fideEvent");
        }
        if self.office.rated_fide.is_none() {
            missing.push("ratedFide");
        }
        if self.office.rated_national.is_none() {
            missing.push("ratedNational");
        }
        missing
    }

    pub fn chess_results_xml(&self) -> Result<String, Error> {
        let snapshot = self.snapshot();
        let flag = |f: Option<bool>| f.map_or("", |f| if f { "1" } else { "0" });
        let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        let number = if self.office.chess_results_for == self.id { self.office.chess_results.as_str() } else { "" };
        writeln!(x, "<tournament number=\"{}\">", escape(number)).ok();
        for (tag, value) in [
            ("name", self.name.as_str()),
            ("city", &self.info.city),
            ("federation", &self.info.federation),
            ("organizer", &self.info.organizer),
            ("arbiter", &self.info.arbiter),
            ("startDate", &self.info.start_date),
            ("endDate", &self.info.end_date),
            ("timeControl", &self.info.time_control),
            ("fideEventId", &self.office.fide_event),
            ("ratedFide", flag(self.office.rated_fide)),
            ("ratedNational", flag(self.office.rated_national)),
        ] {
            writeln!(x, "  <{tag}>{}</{tag}>", escape(value)).ok();
        }
        x.push_str("  <players>\n");
        for p in &snapshot.players {
            writeln!(
                x,
                "    <player no=\"{}\" name=\"{}\" title=\"{}\" rating=\"{}\" fideId=\"{}\" federation=\"{}\" club=\"{}\"/>",
                p.number, escape(&p.name), escape(&p.title), p.rating.map_or(String::new(), |r| r.to_string()),
                p.fide_id.map_or(String::new(), |i| i.to_string()), escape(&p.federation), escape(&p.club),
            )
            .ok();
        }
        x.push_str("  </players>\n");
        for round in &snapshot.rounds {
            writeln!(x, "  <round no=\"{}\">", round.round).ok();
            for g in &round.games {
                writeln!(x, "    <game board=\"{}\" white=\"{}\" black=\"{}\" result=\"{}\"/>", g.board, g.white, g.black, g.result.as_str().unwrap_or_default()).ok();
            }
            for b in &round.byes {
                writeln!(x, "    <bye player=\"{}\" kind=\"{}\"/>", b.player, b.kind.as_str().unwrap_or_default()).ok();
            }
            x.push_str("  </round>\n");
        }
        x.push_str("</tournament>\n");
        Ok(x)
    }
}
