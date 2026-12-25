//! The one-click corrections. Changes of meaning happen only here, at a button.

use serde::Deserialize;

use super::text;
use crate::signup::{Origin, Signup};
use crate::{Error, Tournament};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Act {
    /// Spaces, commas and federation codes: the form only, never the meaning.
    Tidy,
    Ignore { keys: Vec<String> },
    Finished,
    Playoff,
    /// One more round than planned (P09).
    ExtraRound,
    /// Puts the schedule of the copied event back (P07).
    Unshift,
    /// The dates of the event widened to hold every round (P06).
    Span { from: String, to: String },
    /// Contacts and prize money go from the title to the notice (P10).
    MoveContacts,
    StripTitle,
    Notice { text: String },
    /// The word goes from the name and the player leaves from the next round (P20).
    Withdraw { number: u32 },
    /// The number at the end of a name becomes the year of birth (P21).
    BirthYear { number: u32 },
    NationalId { number: u32 },
    /// The list's name and figures for the FIDE ID typed (P28).
    Listed { number: u32, name: String },
    ClearClubs { numbers: Vec<u32> },
    /// The second entry fills what the first left empty, and goes (P25, P26).
    Merge { keep: u32, drop: u32 },
    /// The lines under a divider join the waiting list (P24).
    Waiting { text: String },
    /// Latin letters for a Chinese name (P37).
    Pinyin { numbers: Vec<u32> },
}

impl Tournament {
    pub fn quality_act(&mut self, act: &Act) -> Result<(), Error> {
        match act {
            Act::Tidy => {
                for p in &mut self.players {
                    p.name = text::tidy_name(&p.name);
                    p.federation = text::federation(&p.federation);
                }
            }
            Act::Ignore { keys } => self.office.quality.ignored.extend(keys.iter().cloned()),
            Act::Finished => self.office.quality.finished = true,
            Act::Playoff => self.office.quality.playoff = true,
            Act::ExtraRound => self.rounds_planned = self.rounds.len() as u32 + 1,
            Act::Unshift => {
                let state = &mut self.office.quality;
                if let (Some(_), Some((_, dates))) = (state.shifted.take(), state.schedule_from.take()) {
                    self.info.round_dates = dates;
                }
            }
            Act::Span { from, to } => (self.info.start_date, self.info.end_date) = (from.clone(), to.clone()),
            Act::MoveContacts => {
                if let Some((title, moved, _)) = text::split_contacts(&self.name) {
                    self.rename(&title)?;
                    let notice = &mut self.office.quality.notice;
                    *notice = [notice.as_str(), moved.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join("\n");
                }
            }
            Act::StripTitle => {
                let (title, _) = text::strip_title(&self.name);
                self.rename(&title)?;
            }
            Act::Notice { text } => self.office.quality.notice = text.trim().to_owned(),
            Act::Withdraw { number } => {
                let next = self.rounds.len() as u32 + 1;
                let p = self.player_mut(*number)?;
                if let Some(name) = text::without_withdrawal(&p.name).filter(|n| !n.is_empty()) {
                    p.name = name;
                }
                p.withdrawn_from_round = Some(next);
            }
            Act::BirthYear { number } => {
                let p = self.player_mut(*number)?;
                if let Some((name, year)) = text::trailing_number(&p.name) {
                    p.name = name;
                    if year.len() == 4 {
                        p.birth = year;
                    }
                }
            }
            Act::NationalId { number } => {
                let p = self.player_mut(*number)?;
                if let Some(id) = p.fide_id.take() {
                    p.national_id = id.to_string();
                }
            }
            Act::Listed { number, name } => self.player_mut(*number)?.name = name.clone(),
            Act::Merge { keep, drop } => {
                if keep == drop {
                    return Err(Error::NoSuchEntry);
                }
                let from = self.player_mut(*drop)?.clone();
                let to = self.player_mut(*keep)?;
                to.rating = to.rating.or(from.rating);
                to.fide_id = to.fide_id.or(from.fide_id);
                for (mine, theirs) in [(&mut to.title, from.title), (&mut to.federation, from.federation), (&mut to.birth, from.birth), (&mut to.sex, from.sex), (&mut to.club, from.club), (&mut to.national_id, from.national_id), (&mut to.latin_name, from.latin_name)] {
                    if mine.is_empty() {
                        *mine = theirs;
                    }
                }
                self.remove_player(*drop)?;
            }
            Act::Waiting { text } => {
                for mut player in crate::exchange::parse_players(text) {
                    let intake = &mut self.intake;
                    intake.last_number += 1;
                    let number = intake.last_number;
                    player.signup = Some(Box::new(Signup { number, order: number, origin: Origin::Onsite, waiting: true, ..Signup::default() }));
                    self.registrations.push(player);
                }
            }
            Act::Pinyin { numbers } => {
                for &number in numbers {
                    let p = self.player_mut(number)?;
                    if let Some(latin) = crate::latin_name(&p.name).filter(|_| p.latin_name.is_empty()) {
                        p.latin_name = latin;
                    }
                }
            }
            Act::ClearClubs { numbers } => {
                for &number in numbers {
                    self.player_mut(number)?.club.clear();
                }
            }
        }
        Ok(())
    }

    /// The round dates of a copy follow its new start date (P07).
    pub(crate) fn follow_start(&mut self) {
        let state = &mut self.office.quality;
        let Some((old, dates)) = &state.schedule_from else { return };
        let (Some(from), Some(to)) = (text::day(old), text::day(&self.info.start_date)) else { return };
        let move_by = |days: i64| {
            let shifted = text::schedule(dates).into_iter().map(|(date, time)| {
                let date = text::day(&date).map_or(date, |d| text::date(d + days));
                format!("{date} {time}").trim().to_owned()
            });
            shifted.collect::<Vec<_>>().join(",")
        };
        let days = to - from;
        // Dates typed since are the organiser's and are left alone.
        let before = state.shifted.as_ref().map_or(0, |s| s.1);
        if !dates.is_empty() && (self.info.round_dates.is_empty() || text::schedule(&self.info.round_dates) == text::schedule(&move_by(before))) {
            self.info.round_dates = move_by(days);
            state.shifted = (days != 0).then(|| (old.clone(), days));
        }
    }
}

/// "A", "B"… for the groups of one occasion whose titles are alike (P03).
pub fn fill_sections(all: &mut [Tournament], index: usize, names: &[String]) {
    let Some(of) = all.get(index) else { return };
    let (occasion, name) = (of.group.clone(), crate::online::title::normalise(&of.name));
    let alike = all.iter_mut().filter(|t| t.group == occasion && crate::online::title::normalise(&t.name) == name);
    for (t, section) in alike.zip(names) {
        t.office.quality.section.clone_from(section);
    }
}
