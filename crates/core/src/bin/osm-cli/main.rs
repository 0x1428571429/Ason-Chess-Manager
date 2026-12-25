//! The command line (S19 R85): an event run from a terminal, and the pairing
//! tools (`check`, `generate`, `fuzz`, `stress`, `pairing-input`). Nothing
//! asks a question. Exit codes: 0 done, 1 wrong arguments or an input that is
//! not there, 2 a check failed or the rules refuse, 3 the engine failed,
//! 4 network or remote (no command here reaches out).

mod data;
mod event;
mod lang;
// The desktop program's own store: the same lock, journal and snapshots.
#[path = "../../../../../app/src-tauri/src/store.rs"]
#[allow(dead_code)]
mod store;
mod tools;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use lang::Lang;
use op_core::Error;
use serde_json::Value;

pub struct Failure {
    pub exit: u8,
    pub message: String,
}

/// What a command prints: `text` for a reader, `json` for a program.
pub struct Done {
    pub text: String,
    pub json: Value,
    /// 2 where the command is a check and it did not pass.
    pub exit: u8,
}

impl Done {
    pub fn new(text: impl Into<String>, json: Value) -> Self {
        Done { text: text.into(), json, exit: 0 }
    }
}

pub type Outcome = Result<Done, Failure>;

pub struct Args {
    /// What is not an option or an option's value, in order.
    words: Vec<String>,
    options: Vec<(String, String)>,
    pub lang: Lang,
}

const SWITCHES: [&str; 4] = ["--json", "--accelerated", "--contacts", "--over"];

impl Args {
    fn read(given: impl IntoIterator<Item = String>) -> Result<Self, Failure> {
        let (mut words, mut options) = (Vec::new(), Vec::new());
        let mut given = given.into_iter();
        let mut missing = None;
        while let Some(word) = given.next() {
            if SWITCHES.contains(&word.as_str()) {
                options.push((word, String::new()));
            } else if word.starts_with("--") {
                match given.next() {
                    Some(value) => options.push((word, value)),
                    None => missing = Some(word),
                }
            } else {
                words.push(word);
            }
        }
        let asked = options.iter().find(|o| o.0 == "--lang").map_or("en", |o| o.1.as_str());
        let lang = Lang::of(asked).ok_or_else(|| Failure { exit: 1, message: format!("--lang: {asked}") })?;
        let args = Args { words, options, lang };
        match missing {
            Some(name) => Err(args.fail(1, "needsValue", &name)),
            None => Ok(args),
        }
    }

    pub fn word(&self, at: usize) -> Option<&str> {
        self.words.get(at).map(String::as_str)
    }

    pub fn has(&self, name: &str) -> bool {
        self.options.iter().any(|o| o.0 == name)
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.options.iter().rev().find(|o| o.0 == name).map(|o| o.1.as_str())
    }

    pub fn need(&self, name: &str) -> Result<&str, Failure> {
        self.get(name).ok_or_else(|| self.fail(1, "needsOption", name))
    }

    pub fn number<T: std::str::FromStr>(&self, name: &str) -> Result<Option<T>, Failure> {
        self.get(name).map(|v| v.parse().map_err(|_| self.fail(1, "badNumber", name))).transpose()
    }

    pub fn needed<T: std::str::FromStr>(&self, name: &str) -> Result<T, Failure> {
        self.need(name)?;
        Ok(self.number(name)?.expect("given"))
    }

    pub fn fail(&self, exit: u8, key: &str, what: &str) -> Failure {
        Failure { exit, message: self.lang.say(key, &[what]) }
    }

    /// The exit code that goes with the core's refusal, and its name.
    pub fn refused(&self, error: Error) -> Failure {
        self.code(&error.code())
    }

    pub fn code(&self, code: &str) -> Failure {
        let exit = match code {
            "noValidPairing" | "engine" | "tooManyPlayers" => 3,
            "noSuchEntry" => 1,
            _ => 2,
        };
        self.fail(exit, "refused", code)
    }

    /// The bytes of an input file; one that is not there is a wrong argument.
    pub fn input(&self, path: &str) -> Result<Vec<u8>, Failure> {
        std::fs::read(path).map_err(|_| self.fail(1, "noFile", path))
    }

    pub fn text(&self, path: &str) -> Result<String, Failure> {
        String::from_utf8(self.input(path)?).map_err(|_| self.fail(1, "notText", path))
    }

    /// To `--out`, or to the screen where none is named.
    pub fn write(&self, bytes: &[u8]) -> Outcome {
        match self.get("--out") {
            Some(path) => {
                std::fs::write(path, bytes).map_err(|_| self.fail(1, "notWritten", path))?;
                Ok(Done::new(self.lang.say("written", &[path]), serde_json::json!({ "written": path })))
            }
            None => {
                let text = String::from_utf8_lossy(bytes).into_owned();
                Ok(Done::new(text.trim_end_matches('\n'), serde_json::json!({ "text": text })))
            }
        }
    }

    /// The event file named after the command, which has to exist.
    pub fn file(&self, at: usize) -> Result<PathBuf, Failure> {
        let path = self.word(at).ok_or_else(|| self.fail(1, "needsOption", "FILE"))?;
        let path = PathBuf::from(path);
        if path.is_file() { Ok(path) } else { Err(self.fail(1, "noFile", &path.to_string_lossy())) }
    }
}

fn run(args: &Args) -> Outcome {
    match args.word(0) {
        Some(c @ ("generate" | "pair" | "check" | "fuzz" | "stress" | "pairing-input")) if c != "pair" || args.has("--in") => tools::run(args, c),
        Some(c @ ("export-trf" | "import-trf" | "export-state" | "import-state" | "diff-state" | "merge-state" | "export-sm-xml" | "chess-results" | "validate-pgn" | "import-pgn" | "adjust-pgn" | "report")) => data::run(args, c),
        Some(c) => event::run(args, c),
        None => Err(Failure { exit: 1, message: args.lang.say("usage", &[]) }),
    }
}

/// A reader that has gone away (`| head`) is not an error.
fn say(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn main() -> ExitCode {
    let given = std::env::args().skip(1);
    let (json, outcome) = match Args::read(given) {
        Ok(args) => (args.has("--json"), run(&args)),
        Err(failure) => (false, Err(failure)),
    };
    match outcome {
        Ok(done) => {
            if json {
                say(&done.json.to_string());
            } else if !done.text.is_empty() {
                say(&done.text);
            }
            ExitCode::from(done.exit)
        }
        Err(failure) => {
            eprintln!("{}", failure.message);
            ExitCode::from(failure.exit)
        }
    }
}
