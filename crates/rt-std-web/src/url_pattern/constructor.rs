//! The pattern of a whole URL, divided into those of its parts (URL Pattern Standard, section 1.6).

use super::tokens::{Kind, Policy, Token, tokens};
use super::{Component, Init, Invalid, matches_special, protocol_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Init,
    /// After the scheme, before it is known whether there is a user.
    Authority,
    In(Component),
    Done,
}

struct Parser<'a> {
    input: &'a [char],
    tokens: &'a [Token],
    made: Init,
    state: State,
    /// The first token of the current part.
    start: usize,
    at: usize,
    /// How many tokens the current step goes ahead.
    step: usize,
    /// How many braces are open.
    depth: u32,
    /// How many brackets are open in the host.
    brackets: i32,
    is_special: bool,
}

/// Reads the pattern of a whole URL.
pub(super) fn parse(input: &str) -> Result<Init, Invalid> {
    let input: Vec<char> = input.chars().collect();
    let parser = Parser {
        input: &input,
        tokens: &tokens(&input, Policy::Lenient)?,
        made: Init::default(),
        state: State::Init,
        start: 0,
        at: 0,
        step: 1,
        depth: 0,
        brackets: 0,
        is_special: false,
    };
    parser.run()
}

impl Parser<'_> {
    fn run(mut self) -> Result<Init, Invalid> {
        while let Some(token) = self.tokens.get(self.at) {
            self.step = 1;
            if token.kind == Kind::End {
                match self.state {
                    State::Init => self.start_relative(),
                    State::Authority => self.rewind(State::In(Component::Hostname)),
                    _ => {
                        self.change(State::Done, 0);
                        break;
                    }
                }
            } else if token.kind == Kind::Open {
                self.depth += 1;
            } else if self.depth > 0 {
                self.depth -= u32::from(token.kind == Kind::Close);
            } else {
                self.read()?;
            }
            self.at += self.step;
        }
        if self.made.get(Component::Hostname).is_some() && self.made.get(Component::Port).is_none() {
            self.made.set(Component::Port, String::new());
        }
        Ok(self.made)
    }

    /// Begins a pattern without a scheme again, from the part that it starts with.
    fn start_relative(&mut self) {
        self.rewind(State::Init);
        if self.is('#') {
            self.change(State::In(Component::Hash), 1);
        } else if self.is_search() {
            self.change(State::In(Component::Search), 1);
        } else {
            self.change(State::In(Component::Pathname), 0);
        }
    }

    fn read(&mut self) -> Result<(), Invalid> {
        match self.state {
            State::Init if self.is(':') => self.rewind(State::In(Component::Protocol)),
            State::In(Component::Protocol) if self.is(':') => {
                self.is_special = matches_special(&protocol_of(&self.text())?);
                let has_slashes = self.is_at(self.at + 1, '/') && self.is_at(self.at + 2, '/');
                if has_slashes {
                    self.change(State::Authority, 3);
                } else {
                    let next = if self.is_special { State::Authority } else { State::In(Component::Pathname) };
                    self.change(next, 1);
                }
            }
            State::Authority if self.is('@') => self.rewind(State::In(Component::Username)),
            State::Authority if self.is('/') || self.is_search() || self.is('#') => {
                self.rewind(State::In(Component::Hostname));
            }
            State::In(Component::Username) if self.is(':') => self.change(State::In(Component::Password), 1),
            State::In(Component::Username | Component::Password) if self.is('@') => {
                self.change(State::In(Component::Hostname), 1);
            }
            State::In(Component::Hostname) if self.is('[') => self.brackets += 1,
            State::In(Component::Hostname) if self.is(']') => self.brackets -= 1,
            State::In(Component::Hostname) if self.is(':') && self.brackets == 0 => {
                self.change(State::In(Component::Port), 1);
            }
            State::In(current) => self.read_end(current),
            State::Init | State::Authority | State::Done => {}
        }
        Ok(())
    }

    /// Goes to the part that begins here when `current` can end with it.
    fn read_end(&mut self, current: Component) {
        if matches!(current, Component::Hostname | Component::Port) && self.is('/') {
            self.change(State::In(Component::Pathname), 0);
        } else if (Component::Hostname..=Component::Pathname).contains(&current) && self.is_search() {
            self.change(State::In(Component::Search), 1);
        } else if (Component::Hostname..=Component::Search).contains(&current) && self.is('#') {
            self.change(State::In(Component::Hash), 1);
        }
    }

    /// Ends the current part. Those that the pattern passes over are empty, as they are more general than the next.
    fn change(&mut self, next: State, skipped: usize) {
        if let State::In(current) = self.state {
            self.made.set(current, self.text());
        }
        let current = match self.state {
            State::Authority => Some(Component::Username),
            State::In(current) => Some(current),
            State::Init | State::Done => None,
        };
        if let (Some(current), State::In(next)) = (current, next) {
            let mut fill = |part: Component, text: &str| {
                if current < part && part < next && self.made.get(part).is_none() {
                    self.made.set(part, text.to_owned());
                }
            };
            fill(Component::Hostname, "");
            fill(Component::Pathname, if self.is_special { "/" } else { "" });
            fill(Component::Search, "");
        }
        self.state = next;
        self.at += skipped;
        self.start = self.at;
        self.step = 0;
    }

    /// Reads the current part again as another.
    fn rewind(&mut self, state: State) {
        self.at = self.start;
        self.step = 0;
        self.state = state;
    }

    /// The text of the current part, up to the current token.
    fn text(&self) -> String {
        let place = |at: usize| self.tokens.get(at).map_or(self.input.len(), |token| token.at);
        self.input[place(self.start)..place(self.at)].iter().collect()
    }

    fn is(&self, c: char) -> bool {
        self.is_at(self.at, c)
    }

    /// Whether a token is the character `c` with no other meaning.
    fn is_at(&self, at: usize, c: char) -> bool {
        self.tokens.get(at).is_some_and(|token| {
            matches!(token.kind, Kind::Char | Kind::Escaped | Kind::Invalid) && token.value.chars().eq([c])
        })
    }

    /// Whether the `?` here starts a query, and is not the modifier of a group.
    fn is_search(&self) -> bool {
        if self.is('?') {
            return true;
        }
        let is_mark = self.tokens.get(self.at).is_some_and(|token| token.value == "?");
        let before = self.at.checked_sub(1).and_then(|at| self.tokens.get(at));
        let is_group =
            before.is_some_and(|token| matches!(token.kind, Kind::Name | Kind::Regexp | Kind::Close | Kind::Asterisk));
        is_mark && !is_group
    }
}
