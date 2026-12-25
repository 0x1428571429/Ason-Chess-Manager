//! S26: where each round stands between pairing and the last result.

use serde::{Deserialize, Serialize};

use crate::{Error, GameResult, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RoundState {
    NotPaired,
    Draft,
    Reviewed,
    Published,
    Complete,
}

/// What made a round public (S26 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PublishedBy {
    Button,
    Print,
    Results,
    Import,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Publication {
    /// Milliseconds since 1970; 0 until the program that saves the change says.
    pub at: u64,
    pub how: PublishedBy,
}

impl Tournament {
    /// The state of round `round`, counted from 1.
    pub fn round_state(&self, round: u32) -> RoundState {
        let Some(paired) = (round as usize).checked_sub(1).and_then(|i| self.rounds.get(i)) else { return RoundState::NotPaired };
        let entered = |b: &crate::Board| b.result.is_some_and(|r| r != GameResult::Adjourned);
        if !paired.partial && paired.boards.iter().all(entered) {
            RoundState::Complete
        } else if self.desk.published.contains(&round) || (!self.desk.review_before_publish && paired.boards.iter().any(|b| b.result.is_some())) {
            // The second half reads files saved before rounds had a state.
            RoundState::Published
        } else if self.desk.reviewed.contains(&round) {
            RoundState::Reviewed
        } else {
            RoundState::Draft
        }
    }

    pub fn round_states(&self) -> Vec<RoundState> {
        (1..=self.rounds.len() as u32).map(|r| self.round_state(r)).collect()
    }

    fn known_round(&self, round: u32) -> Result<(), Error> {
        if round == 0 || round > self.rounds.len() as u32 {
            return Err(Error::NoSuchEntry);
        }
        Ok(())
    }

    fn mark_public(&mut self, round: u32, how: PublishedBy) {
        if self.desk.published.insert(round) {
            self.desk.publication.insert(round, Publication { at: 0, how });
            self.desk.fresh_publications.0.push(round);
        }
    }

    /// May the round go public: not while it waits for a required review.
    fn may_publish(&self, round: u32) -> bool {
        !self.desk.review_before_publish || self.desk.reviewed.contains(&round) || self.desk.published.contains(&round)
    }

    /// The publish button.
    pub fn publish_round(&mut self, round: u32) -> Result<(), Error> {
        self.known_round(round)?;
        if !self.may_publish(round) {
            return Err(Error::NeedReview);
        }
        self.mark_public(round, PublishedBy::Button);
        Ok(())
    }

    /// The reviewer has been through the round.
    pub fn review_round(&mut self, round: u32) -> Result<(), Error> {
        self.known_round(round)?;
        self.desk.reviewed.insert(round);
        Ok(())
    }

    /// Pairing lists of these rounds were put on paper or into a file.
    pub fn mark_printed(&mut self, rounds: &[u32]) {
        for &round in rounds {
            if self.known_round(round).is_ok() && self.may_publish(round) {
                self.mark_public(round, PublishedBy::Print);
            }
        }
    }

    /// The first result of a round says it has been seen.
    pub(crate) fn note_entry(&mut self, round: u32) {
        if self.may_publish(round) {
            self.mark_public(round, PublishedBy::Results);
        }
    }

    /// Rounds that came in from a report were public where they were played.
    pub(crate) fn publish_imported(&mut self) {
        for round in 1..=self.rounds.len() as u32 {
            self.mark_public(round, PublishedBy::Import);
        }
    }

    /// Gives the publications made by the last change their time.
    /// True if there was one to give it to.
    pub fn stamp_publications(&mut self, now: u64) -> bool {
        // Only what this change published: an older one with no time keeps none,
        // or opening an event would count as changing it.
        let mut any = self.stamp_entries(now);
        for round in std::mem::take(&mut self.desk.fresh_publications.0) {
            if let Some(publication) = self.desk.publication.get_mut(&round) {
                publication.at = now;
                any = now != 0;
            }
        }
        any
    }

    pub fn set_round_options(&mut self, review_before_publish: bool, public_explanations: bool) {
        self.desk.review_before_publish = review_before_publish;
        self.desk.public_explanations = public_explanations;
    }
}
