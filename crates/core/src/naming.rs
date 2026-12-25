//! A new event and its name.

use crate::{Error, System, Tournament};

impl Tournament {
    pub fn new(name: &str, system: System, rounds_planned: u32) -> Self {
        Tournament {
            name: name.trim().to_owned(),
            system,
            rounds_planned,
            cycles: 1,
            swap_last: system == System::RoundRobin,
            ..Tournament::default()
        }
    }

    pub fn rename(&mut self, name: &str) -> Result<(), Error> {
        if name.trim().is_empty() {
            return Err(Error::EmptyName);
        }
        self.name = name.trim().to_owned();
        Ok(())
    }
}
