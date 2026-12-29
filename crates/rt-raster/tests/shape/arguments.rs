//! The options of a test, as those of the command of HarfBuzz: `--name value` or `--name=value`.

use std::fmt::Display;
use std::str::FromStr;

pub struct Arguments(Vec<String>);

impl Arguments {
    pub fn new(words: Vec<String>) -> Arguments {
        Arguments(words)
    }

    /// Whether the option without a value is there.
    pub fn contains(&mut self, name: &str) -> bool {
        self.0.iter().any(|word| word == name)
    }

    pub fn opt_value_from_fn<T>(
        &mut self,
        name: &str,
        read: impl Fn(&str) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        let after = |word: &str| word.strip_prefix(name)?.strip_prefix('=').map(str::to_owned);
        let next = || self.0.iter().skip_while(|word| *word != name).nth(1).cloned();
        let value = self.0.iter().find_map(|word| after(word)).or_else(next);
        value.map(|value| read(&value)).transpose()
    }

    pub fn opt_value_from_str<T: FromStr<Err: Display>>(&mut self, name: &str) -> Result<Option<T>, String> {
        self.opt_value_from_fn(name, |value| value.parse().map_err(|error: T::Err| error.to_string()))
    }
}
