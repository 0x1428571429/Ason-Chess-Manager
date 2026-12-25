//! What a screen asks of the checker and the generator, the same for the
//! desktop program and both web builds.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::generator::{self, Params};
use crate::{Error, Tournament};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Call {
    /// The event at `index`, or a TRF report where one is given.
    Check { index: usize, trf: Option<String> },
    EngineInput { index: usize, round: u32 },
    /// A generated event as a TRF report; nothing is added to the list.
    GenerateTrf { params: Params, name: String },
}

impl Call {
    pub fn run(self, all: &[Tournament]) -> Result<Value, Error> {
        let at = |index: usize| all.get(index).ok_or(Error::NoSuchEntry);
        Ok(match self {
            Call::Check { index, trf } => {
                let read;
                let event = match &trf {
                    Some(text) => {
                        read = Tournament::from_trf(text)?;
                        &read
                    }
                    None => at(index)?,
                };
                let names: Vec<&str> = event.players.iter().map(|p| p.name.as_str()).collect();
                json!({ "report": event.check_pairings(), "names": names })
            }
            Call::EngineInput { index, round } => {
                let event = at(index)?;
                let files = event.engine_files(round)?;
                json!({ "name": event.name, "bytes": files.zip(), "trf": files.trf })
            }
            Call::GenerateTrf { params, name } => json!(generator::generate(&params, &name)?.trf()),
        })
    }
}
