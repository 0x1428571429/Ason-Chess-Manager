//! Who is in the event: entering, changing and removing players, and the
//! settings form.

use crate::{exchange, numbers, Error, Info, Player, System, TieBreakSpec, Tournament};

impl Tournament {
    fn started(&self) -> bool {
        !self.rounds.is_empty()
    }

    /// Before the first round the starting list is sorted by rating, title, name.
    /// A late entry (Swiss only) goes to the end, so that numbers stay put, and
    /// gets a zero-point bye for each round missed.
    pub fn add_player(&mut self, player: Player) -> Result<(), Error> {
        self.add_players(vec![player])
    }

    /// Adds a whole list, all or nothing, sorting once.
    /// The settings form. Cycles are fixed once a round has been paired.
    #[allow(clippy::too_many_arguments)]
    pub fn set_options(
        &mut self,
        info: Info,
        rounds: u32,
        cycles: u32,
        protect_club: bool,
        accelerated: bool,
        tie_breaks: Vec<TieBreakSpec>,
        rate_special: bool,
    ) -> Result<(), Error> {
        // Only a number newly typed is held to what the field allows.
        let teams = self.teams.as_deref().map(|e| e.teams.len());
        let most = if teams.is_some() { self.most_team_rounds() } else { self.most_rounds() };
        if self.system == System::Swiss && rounds != self.rounds_planned && teams.unwrap_or(self.players.len()) >= 2 && rounds > most * if self.two_games { 2 } else { 1 } {
            return Err(Error::TooManyRounds);
        }
        self.rate_special = rate_special;
        self.info = info;
        self.follow_start();
        let rounds = if self.two_games { rounds + rounds % 2 } else { rounds };
        self.rounds_planned = rounds.max(self.rounds.len() as u32);
        if self.rounds.is_empty() {
            self.cycles = cycles.clamp(1, 30);
        }
        self.protect_club = protect_club;
        self.accelerated = accelerated;
        self.set_tie_breaks(tie_breaks);
        Ok(())
    }

    /// Rounds in which everyone can still be given a new opponent.
    pub fn most_rounds(&self) -> u32 {
        let players = self.players.len() as u32;
        (players + players % 2).saturating_sub(1)
    }

    /// Before round 1 an event may still become a round robin, or a Swiss again.
    pub fn set_system(&mut self, system: System) -> Result<(), Error> {
        if !self.rounds.is_empty() {
            return Err(Error::AlreadyStarted);
        }
        self.system = system;
        self.knockout = None;
        if system != System::Swiss && self.two_games {
            self.two_games = false;
            self.rounds_planned = self.rounds_planned.div_ceil(2);
        }
        self.swap_last = system == System::RoundRobin;
        if system == System::RoundRobin {
            self.rounds_planned = match &self.teams {
                Some(_) => self.most_team_rounds() * self.cycles.max(1),
                None => self.round_robin_length(),
            };
        }
        Ok(())
    }

    /// Accepts or turns down the registration at this place in the list.
    pub fn decide_registration(&mut self, place: usize, accept: bool) -> Result<(), Error> {
        let verdict = if accept { crate::signup::Verdict::Accept } else { crate::signup::Verdict::Reject };
        self.signup(crate::signup::Action::Decide { places: vec![place], verdict })
    }

    /// Takes pasted text: a player list is entered as it is, while what the
    /// registration page wrote is checked and queued for the arbiter.
    pub fn add_text(&mut self, text: &str) -> Result<(), Error> {
        self.add_text_late(text, numbers::Late::default(), "")
    }

    /// The same, saying how those who come after the start come in.
    pub fn add_text_late(&mut self, text: &str, late: numbers::Late, at: &str) -> Result<(), Error> {
        let players = exchange::parse_players(text);
        if !exchange::is_registration(text) {
            return self.enter(players, late, at);
        }
        let mut refused = None;
        let mut taken = false;
        for player in players {
            match self.register(player) {
                Ok(()) => taken = true,
                Err(error) => refused = refused.or(Some(error)),
            }
        }
        match refused {
            Some(error) if !taken => Err(error),
            _ => Ok(()),
        }
    }

    pub fn add_players(&mut self, players: Vec<Player>) -> Result<(), Error> {
        self.enter(players, numbers::Late::default(), "")
    }

    fn enter(&mut self, mut players: Vec<Player>, late: numbers::Late, at: &str) -> Result<(), Error> {
        for player in &mut players {
            // A pasted national category is no title (S34 T-Q-16).
            if self.discipline == crate::Discipline::default() {
                crate::office::quality::fields::category_from_title(player);
            }
            player.name = player.name.trim().to_owned();
            if player.name.is_empty() {
                return Err(Error::EmptyName);
            }
        }
        if self.started() && self.system == System::RoundRobin {
            return Err(Error::AlreadyStarted);
        }
        if self.started() {
            return self.take_late(players, late, at);
        }
        self.players.append(&mut players);
        self.rank_players();
        Ok(())
    }

    /// Changes a player's details. Before the first round the list is sorted
    /// again; afterwards the starting number stays.
    pub fn update_player(&mut self, number: u32, mut player: Player) -> Result<(), Error> {
        player.name = player.name.trim().to_owned();
        if player.name.is_empty() {
            return Err(Error::EmptyName);
        }
        // Set with the prize table, not with the player's details.
        let was = self.player_mut(number)?;
        player.no_prize = was.no_prize;
        player.settle_latin(was);
        *self.player_mut(number)? = player;
        if !self.started() {
            self.rank_players();
        }
        Ok(())
    }

    pub(crate) fn player_mut(&mut self, number: u32) -> Result<&mut Player, Error> {
        (number as usize)
            .checked_sub(1)
            .and_then(|i| self.players.get_mut(i))
            .ok_or(Error::NoSuchEntry)
    }

    pub fn remove_player(&mut self, number: u32) -> Result<(), Error> {
        if self.started() {
            return Err(Error::AlreadyStarted);
        }
        self.player_mut(number)?;
        self.players.remove(number as usize - 1);
        for player in &mut self.players {
            player.manual_order = player.manual_order.map(|n| n - u32::from(n > number));
        }
        let to: Vec<u32> = (1..=self.players.len() as u32 + 1)
            .map(|n| if n == number { 0 } else { n - u32::from(n > number) })
            .collect();
        self.desk.renumber(&to);
        self.renumber_teams(&to);
        Ok(())
    }
}
