//! The words the command line and the terminal screen say, in the program's
//! languages. English unless `--lang` asks otherwise, whatever the system says.

use serde_json::Value;

const WORDS: &str = include_str!("lang.json");

pub struct Lang(Value);

impl Lang {
    pub fn of(code: &str) -> Option<Lang> {
        let all: Value = serde_json::from_str(WORDS).expect("lang.json");
        all.get(code).cloned().map(Lang)
    }

    /// The sentence for `key`, `{}` taken from `with` in turn.
    pub fn say(&self, key: &str, with: &[&str]) -> String {
        let mut text = self.0.get(key).and_then(Value::as_str).unwrap_or(key).to_owned();
        for part in with {
            text = text.replacen("{}", part, 1);
        }
        text
    }
}
