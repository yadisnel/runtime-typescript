//! The arguments of `rt` (040 FR-002): the options every command takes, and those of each command, read against the
//! table of [`crate::commands`].

use std::path::Path;

use rtc_diag::explain::nearest;

use crate::commands::{COMMANDS, CommandSpec, OptionSpec};

/// When the output has colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    /// When it goes to a terminal and `NO_COLOR` is not set.
    #[default]
    Auto,
    /// Always.
    Always,
    /// Never.
    Never,
}

/// The options every command takes.
pub const GLOBAL: &[OptionSpec] = &[
    OptionSpec { name: "--quiet", value: None, help: "print errors only" },
    OptionSpec { name: "--verbose", value: None, help: "print each step" },
    OptionSpec { name: "--color", value: Some("auto|always|never"), help: "when to use colours" },
    OptionSpec { name: "--offline", value: None, help: "do not use the network" },
    OptionSpec { name: "--locked", value: None, help: "fail if rt.lock would change" },
    OptionSpec { name: "--frozen", value: None, help: "the same as --offline --locked" },
    OptionSpec { name: "--manifest-path", value: Some("file"), help: "the rt.toml to use" },
    OptionSpec { name: "--jobs", value: Some("n"), help: "how many threads to use" },
    OptionSpec { name: "-C", value: Some("dir"), help: "run as if started in this folder" },
    OptionSpec { name: "--help", value: None, help: "print the help of the command" },
];

/// What was asked: a command, its options and its arguments.
#[derive(Clone, Debug)]
pub struct Invocation {
    /// The command.
    pub command: &'static CommandSpec,
    /// The options given, with the value of those that take one.
    options: Vec<(&'static str, String)>,
    /// The arguments that are not options.
    pub arguments: Vec<String>,
    /// What follows `--`.
    pub rest: Vec<String>,
}

/// Why the arguments are not understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageError {
    /// What is wrong.
    pub message: String,
    /// The command whose help tells the right form; none for `rt` itself.
    pub command: Option<&'static str>,
}

impl Invocation {
    /// Whether an option was given.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.options.iter().any(|(given, _)| *given == name)
    }

    /// The value of an option; the last one when it is given twice.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        self.options.iter().rev().find(|(given, _)| *given == name).map(|(_, value)| value.as_str())
    }

    /// The folder the command runs in: that of `-C`, or the current one.
    #[must_use]
    pub fn folder(&self) -> &Path {
        Path::new(self.value("-C").unwrap_or("."))
    }

    /// When the output has colours.
    #[must_use]
    pub fn color(&self) -> Color {
        match self.value("--color") {
            Some("always") => Color::Always,
            Some("never") => Color::Never,
            _ => Color::Auto,
        }
    }

    /// Whether the network is not used.
    #[must_use]
    pub fn offline(&self) -> bool {
        self.has("--offline") || self.has("--frozen")
    }

    /// Whether `rt.lock` may not change.
    #[must_use]
    pub fn locked(&self) -> bool {
        self.has("--locked") || self.has("--frozen")
    }
}

/// Reads the arguments after the name of the program.
///
/// # Errors
///
/// The first thing that is not understood.
pub fn parse(given: &[String]) -> Result<Invocation, UsageError> {
    let mut reader = Reader { command: None, options: Vec::new(), arguments: Vec::new() };
    let mut words = given.iter();
    let mut rest = Vec::new();
    while let Some(word) = words.next() {
        if word == "--" {
            rest = words.cloned().collect();
            break;
        }
        if word.len() > 1 && word.starts_with('-') {
            reader.option(word, &mut words)?;
        } else if reader.command.is_none() {
            reader.command = Some(command(word)?);
        } else {
            reader.arguments.push(word.clone());
        }
    }
    reader.finish(rest)
}

/// The command of a name.
pub(crate) fn command(name: &str) -> Result<&'static CommandSpec, UsageError> {
    COMMANDS.iter().find(|spec| spec.name == name).ok_or_else(|| {
        let near = nearest(name, COMMANDS.iter().map(|spec| spec.name));
        let hint = near.map(|near| format!("; did you mean `{near}`?")).unwrap_or_default();
        UsageError { message: format!("`rt` has no command `{name}`{hint}"), command: None }
    })
}

struct Reader {
    command: Option<&'static CommandSpec>,
    options: Vec<(&'static str, String)>,
    arguments: Vec<String>,
}

impl Reader {
    fn wrong(&self, message: String) -> UsageError {
        UsageError { message, command: self.command.map(|spec| spec.name) }
    }

    fn option(&mut self, word: &str, words: &mut std::slice::Iter<'_, String>) -> Result<(), UsageError> {
        let (name, attached) = word.split_once('=').map_or((word, None), |(name, value)| (name, Some(value)));
        let name = match name {
            "-h" => "--help",
            "-V" => "--version",
            other => other,
        };
        let own = self.command.map_or(&[][..], |spec| spec.options);
        // Before a command, `rt --version` is the command `version`.
        if self.command.is_none() && name == "--version" && attached.is_none() {
            self.command = Some(command("version")?);
            return Ok(());
        }
        let Some(spec) = own.iter().chain(GLOBAL).find(|spec| spec.name == name) else {
            let near = nearest(name, own.iter().chain(GLOBAL).map(|spec| spec.name));
            let hint = near.map(|near| format!("; did you mean `{near}`?")).unwrap_or_default();
            let owner = self.command.map_or("rt".to_owned(), |spec| format!("rt {}", spec.name));
            return Err(self.wrong(format!("`{owner}` has no option `{name}`{hint}")));
        };
        let value = match (spec.value, attached) {
            (None, None) => String::new(),
            (None, Some(_)) => return Err(self.wrong(format!("`{name}` takes no value"))),
            (Some(_), Some(value)) => value.to_owned(),
            (Some(form), None) => match words.next() {
                Some(value) => value.clone(),
                None => return Err(self.wrong(format!("`{name}` needs a value: {form}"))),
            },
        };
        self.check_value(spec, &value)?;
        self.options.push((spec.name, value));
        Ok(())
    }

    /// An option whose form lists words takes one of them, and `--jobs` a number of threads.
    fn check_value(&self, spec: &OptionSpec, value: &str) -> Result<(), UsageError> {
        let Some(form) = spec.value else { return Ok(()) };
        if form.contains('|') && !form.split('|').any(|word| word == value) {
            return Err(self.wrong(format!("`{}` is one of {}, not `{value}`", spec.name, form.replace('|', ", "))));
        }
        if form == "n" && !value.parse::<u16>().is_ok_and(|n| n > 0) {
            return Err(self.wrong(format!("`{}` is a number from 1 to {}, not `{value}`", spec.name, u16::MAX)));
        }
        Ok(())
    }

    fn finish(self, rest: Vec<String>) -> Result<Invocation, UsageError> {
        let Some(spec) = self.command else {
            // `rt` alone, and `rt --help`, print the general help.
            return Ok(Invocation { command: command("help")?, options: self.options, arguments: Vec::new(), rest });
        };
        // `rt explain --help` is `rt help explain`.
        if self.options.iter().any(|(name, _)| *name == "--help") {
            let arguments = vec![spec.name.to_owned()];
            return Ok(Invocation { command: command("help")?, options: self.options, arguments, rest });
        }
        if let Some(extra) = self.arguments.get(spec.max_arguments) {
            return Err(self.wrong(format!("`rt {}` does not take the argument `{extra}`", spec.name)));
        }
        Ok(Invocation { command: spec, options: self.options, arguments: self.arguments, rest })
    }
}
