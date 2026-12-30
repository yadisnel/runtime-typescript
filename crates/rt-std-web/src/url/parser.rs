//! The basic URL parser (URL Standard, section 4.4), with a function for each of its states.

use super::encode::{CONTROL, FRAGMENT, PATH, QUERY, SPECIAL_QUERY, USERINFO, encoded, push};
use super::host::Host;
use super::{FILE, Path, Url, default_port, is_special};

/// What the parser reads next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    SchemeStart,
    Scheme,
    NoScheme,
    SpecialRelativeOrAuthority,
    PathOrAuthority,
    Relative,
    RelativeSlash,
    SpecialAuthoritySlashes,
    SpecialAuthorityIgnoreSlashes,
    Authority,
    Host,
    Hostname,
    Port,
    File,
    FileSlash,
    FileHost,
    PathStart,
    Path,
    OpaquePath,
    Query,
    Fragment,
}

/// What a state does with a character.
enum Step {
    /// It took the character.
    Next,
    /// The state that is now the current one reads the same character.
    Again,
    /// The change of a part ends here.
    Done,
    /// It is no URL.
    Failure,
}

/// What the parser has read of the user and the password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Credentials {
    /// No `@`.
    None,
    /// The user.
    Username,
    /// The user and the `:` after it.
    Password,
}

struct Parser<'a> {
    input: Vec<char>,
    at: usize,
    base: Option<&'a Url>,
    url: &'a mut Url,
    /// The state that it began with, when it changes a part of a URL instead of reading a whole one.
    change: Option<State>,
    state: State,
    buffer: String,
    credentials: Credentials,
    is_in_brackets: bool,
}

/// Reads a whole URL.
pub(super) fn parse(text: &str, base: Option<&Url>) -> Option<Url> {
    let mut url = Url {
        scheme: String::new(),
        username: String::new(),
        password: String::new(),
        host: None,
        port: None,
        path: Path::Parts(Vec::new()),
        query: None,
        fragment: None,
    };
    let text = text.trim_matches(|c: char| c <= ' ');
    let is_right = Parser::new(text, base, &mut url, None).run();
    is_right.then_some(url)
}

/// Reads `text` as the part of `url` that begins with `state`. Whether it was right.
pub(super) fn change(url: &mut Url, text: &str, state: State) -> bool {
    Parser::new(text, None, url, Some(state)).run()
}

fn is_drive_letter(text: &str) -> bool {
    matches!(text.as_bytes(), [letter, b':' | b'|'] if letter.is_ascii_alphabetic())
}

fn is_single_dot(part: &str) -> bool {
    part == "." || part.eq_ignore_ascii_case("%2e")
}

fn is_double_dot(part: &str) -> bool {
    [".%2e", "%2e.", "%2e%2e", ".."].iter().any(|dots| part.eq_ignore_ascii_case(dots))
}

impl<'a> Parser<'a> {
    fn new(text: &str, base: Option<&'a Url>, url: &'a mut Url, state: Option<State>) -> Self {
        Self {
            input: text.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect(),
            at: 0,
            base,
            url,
            change: state,
            state: state.unwrap_or(State::SchemeStart),
            buffer: String::new(),
            credentials: Credentials::None,
            is_in_brackets: false,
        }
    }

    /// Reads every character and the end. Whether it was right.
    fn run(mut self) -> bool {
        loop {
            let c = self.input.get(self.at).copied();
            match self.step(c) {
                Step::Next if c.is_none() => return true,
                Step::Next => self.at += 1,
                Step::Again => {}
                Step::Done => return true,
                Step::Failure => return false,
            }
        }
    }

    fn step(&mut self, c: Option<char>) -> Step {
        match self.state {
            State::SchemeStart => self.scheme_start(c),
            State::Scheme => self.scheme(c),
            State::NoScheme => self.no_scheme(c),
            State::SpecialRelativeOrAuthority => self.special_relative_or_authority(c),
            State::PathOrAuthority => self.path_or_authority(c),
            State::Relative => self.relative(c),
            State::RelativeSlash => self.relative_slash(c),
            State::SpecialAuthoritySlashes => self.special_authority_slashes(c),
            State::SpecialAuthorityIgnoreSlashes => match c {
                Some('/' | '\\') => Step::Next,
                _ => self.again(State::Authority),
            },
            State::Authority => self.authority(c),
            State::Host | State::Hostname => self.host(c),
            State::Port => self.port(c),
            State::File => self.file(c),
            State::FileSlash => self.file_slash(c),
            State::FileHost => self.file_host(c),
            State::PathStart => self.path_start(c),
            State::Path => self.path(c),
            State::OpaquePath => self.opaque_path(c),
            State::Query => self.query(c),
            State::Fragment => self.fragment(c),
        }
    }

    const fn next(&mut self, state: State) -> Step {
        self.state = state;
        Step::Next
    }

    const fn again(&mut self, state: State) -> Step {
        self.state = state;
        Step::Again
    }

    /// The characters after the current one.
    fn rest(&self) -> &[char] {
        self.input.get(self.at + 1..).unwrap_or_default()
    }

    /// Whether `c` is a slash, or a backslash that a special scheme takes for one.
    fn is_slash(&self, c: Option<char>) -> bool {
        c == Some('/') || (c == Some('\\') && self.url.is_special())
    }

    /// Whether `c` ends the authority.
    fn is_end(&self, c: Option<char>) -> bool {
        matches!(c, None | Some('?' | '#')) || self.is_slash(c)
    }

    /// Whether a drive letter of Windows starts at the current character.
    fn is_at_drive_letter(&self) -> bool {
        match self.input.get(self.at..).unwrap_or_default() {
            [letter, ':' | '|'] => letter.is_ascii_alphabetic(),
            [letter, ':' | '|', next, ..] => letter.is_ascii_alphabetic() && matches!(next, '/' | '\\' | '?' | '#'),
            _ => false,
        }
    }

    fn parts(&mut self) -> &mut Vec<String> {
        if matches!(self.url.path, Path::Opaque(_)) {
            self.url.path = Path::Parts(Vec::new());
        }
        match &mut self.url.path {
            Path::Parts(parts) => parts,
            Path::Opaque(_) => unreachable!("the path has just been made of parts"),
        }
    }

    /// Goes to the folder above. A drive letter has none.
    fn shorten(&mut self) {
        let is_file = self.url.scheme == FILE;
        let parts = self.parts();
        let is_drive = is_file && matches!(parts.as_slice(), [drive] if is_drive_letter(drive) && drive.ends_with(':'));
        if !is_drive {
            parts.pop();
        }
    }

    fn start_query(&mut self) -> Step {
        self.url.query = Some(String::new());
        self.next(State::Query)
    }

    fn start_fragment(&mut self) -> Step {
        self.url.fragment = Some(String::new());
        self.next(State::Fragment)
    }

    fn scheme_start(&mut self, c: Option<char>) -> Step {
        match c {
            Some(c) if c.is_ascii_alphabetic() => {
                self.buffer.push(c.to_ascii_lowercase());
                self.next(State::Scheme)
            }
            _ if self.change.is_some() => Step::Failure,
            _ => self.again(State::NoScheme),
        }
    }

    fn scheme(&mut self, c: Option<char>) -> Step {
        match c {
            Some(c) if c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.') => {
                self.buffer.push(c.to_ascii_lowercase());
                Step::Next
            }
            Some(':') if self.change.is_some() => self.change_scheme(),
            Some(':') => {
                self.url.scheme = std::mem::take(&mut self.buffer);
                self.after_scheme()
            }
            _ if self.change.is_some() => Step::Failure,
            _ => {
                self.buffer.clear();
                self.at = 0;
                self.again(State::NoScheme)
            }
        }
    }

    fn change_scheme(&mut self) -> Step {
        let is_file = self.buffer == FILE;
        let cannot = self.url.is_special() != is_special(&self.buffer)
            || (is_file && (self.url.has_credentials() || self.url.port.is_some()))
            || (self.url.scheme == FILE && matches!(self.url.host, None | Some(Host::Empty)));
        if cannot {
            return Step::Done;
        }
        self.url.scheme = std::mem::take(&mut self.buffer);
        if default_port(&self.url.scheme) == self.url.port {
            self.url.port = None;
        }
        Step::Done
    }

    fn after_scheme(&mut self) -> Step {
        if self.url.scheme == FILE {
            return self.next(State::File);
        }
        if self.url.is_special() {
            let has_same_base = self.base.is_some_and(|base| base.scheme == self.url.scheme);
            return self.next(if has_same_base {
                State::SpecialRelativeOrAuthority
            } else {
                State::SpecialAuthoritySlashes
            });
        }
        if self.rest().first() == Some(&'/') {
            self.at += 1;
            return self.next(State::PathOrAuthority);
        }
        self.url.path = Path::Opaque(String::new());
        self.next(State::OpaquePath)
    }

    fn no_scheme(&mut self, c: Option<char>) -> Step {
        let Some(base) = self.base else { return Step::Failure };
        if matches!(base.path, Path::Opaque(_)) {
            if c != Some('#') {
                return Step::Failure;
            }
            self.url.scheme.clone_from(&base.scheme);
            self.url.path = base.path.clone();
            self.url.query.clone_from(&base.query);
            return self.start_fragment();
        }
        self.again(if base.scheme == FILE { State::File } else { State::Relative })
    }

    fn special_relative_or_authority(&mut self, c: Option<char>) -> Step {
        if c == Some('/') && self.rest().first() == Some(&'/') {
            self.at += 1;
            return self.next(State::SpecialAuthorityIgnoreSlashes);
        }
        self.again(State::Relative)
    }

    const fn path_or_authority(&mut self, c: Option<char>) -> Step {
        if matches!(c, Some('/')) { self.next(State::Authority) } else { self.again(State::Path) }
    }

    /// Takes the user, the host and the port of the base.
    fn take_authority(&mut self) {
        let Some(base) = self.base else { return };
        self.url.username.clone_from(&base.username);
        self.url.password.clone_from(&base.password);
        self.url.host.clone_from(&base.host);
        self.url.port = base.port;
    }

    fn relative(&mut self, c: Option<char>) -> Step {
        let Some(base) = self.base else { return Step::Failure };
        self.url.scheme.clone_from(&base.scheme);
        if self.is_slash(c) {
            return self.next(State::RelativeSlash);
        }
        self.take_authority();
        self.url.path = base.path.clone();
        self.url.query.clone_from(&base.query);
        match c {
            Some('?') => self.start_query(),
            Some('#') => self.start_fragment(),
            Some(_) => {
                self.url.query = None;
                self.shorten();
                self.again(State::Path)
            }
            None => Step::Next,
        }
    }

    fn relative_slash(&mut self, c: Option<char>) -> Step {
        if self.is_slash(c) {
            let is_special = self.url.is_special();
            return self.next(if is_special { State::SpecialAuthorityIgnoreSlashes } else { State::Authority });
        }
        self.take_authority();
        self.again(State::Path)
    }

    fn special_authority_slashes(&mut self, c: Option<char>) -> Step {
        if c == Some('/') && self.rest().first() == Some(&'/') {
            self.at += 1;
            return self.next(State::SpecialAuthorityIgnoreSlashes);
        }
        self.again(State::SpecialAuthorityIgnoreSlashes)
    }

    fn authority(&mut self, c: Option<char>) -> Step {
        if c == Some('@') {
            // An `@` before the last one is of the user or of the password.
            let before = std::mem::take(&mut self.buffer);
            if self.credentials == Credentials::None {
                self.credentials = Credentials::Username;
            } else {
                self.credential('@');
            }
            before.chars().for_each(|c| self.credential(c));
            return Step::Next;
        }
        if self.is_end(c) {
            if self.credentials != Credentials::None && self.buffer.is_empty() {
                return Step::Failure;
            }
            self.at -= self.buffer.chars().count();
            self.buffer.clear();
            return self.again(State::Host);
        }
        self.buffer.extend(c);
        Step::Next
    }

    fn credential(&mut self, c: char) {
        let is_password = self.credentials == Credentials::Password;
        if c == ':' && !is_password {
            self.credentials = Credentials::Password;
            return;
        }
        push(if is_password { &mut self.url.password } else { &mut self.url.username }, c, USERINFO);
    }

    fn host(&mut self, c: Option<char>) -> Step {
        if self.change.is_some() && self.url.scheme == FILE {
            return self.again(State::FileHost);
        }
        let is_port = c == Some(':') && !self.is_in_brackets;
        if !is_port && !self.is_end(c) {
            self.is_in_brackets = match c {
                Some('[') => true,
                Some(']') => false,
                _ => self.is_in_brackets,
            };
            self.buffer.extend(c);
            return Step::Next;
        }
        if self.buffer.is_empty() {
            let is_needed = self.url.has_credentials() || self.url.port.is_some();
            if is_port || self.url.is_special() || (self.change.is_some() && is_needed) {
                return Step::Failure;
            }
        }
        if is_port && self.change == Some(State::Hostname) {
            return Step::Failure;
        }
        let Some(host) = Host::parse(&self.buffer, self.url.is_special()) else { return Step::Failure };
        self.url.host = Some(host);
        self.buffer.clear();
        match (is_port, self.change.is_some()) {
            (true, _) => self.next(State::Port),
            (false, true) => Step::Done,
            (false, false) => self.again(State::PathStart),
        }
    }

    fn port(&mut self, c: Option<char>) -> Step {
        if let Some(digit) = c.filter(char::is_ascii_digit) {
            self.buffer.push(digit);
            return Step::Next;
        }
        if !self.is_end(c) && self.change.is_none() {
            return Step::Failure;
        }
        if !self.buffer.is_empty() {
            let digits = self.buffer.trim_start_matches('0');
            let port = if digits.is_empty() { Ok(0) } else { digits.parse::<u16>() };
            let Ok(port) = port else { return Step::Failure };
            self.url.port = Some(port).filter(|port| default_port(&self.url.scheme) != Some(*port));
            self.buffer.clear();
            if self.change.is_some() {
                return Step::Done;
            }
        }
        if self.change.is_some() { Step::Failure } else { self.again(State::PathStart) }
    }

    fn file(&mut self, c: Option<char>) -> Step {
        FILE.clone_into(&mut self.url.scheme);
        self.url.host = Some(Host::Empty);
        if matches!(c, Some('/' | '\\')) {
            return self.next(State::FileSlash);
        }
        let Some(base) = self.base.filter(|base| base.scheme == FILE) else { return self.again(State::Path) };
        self.url.host.clone_from(&base.host);
        self.url.path = base.path.clone();
        self.url.query.clone_from(&base.query);
        match c {
            Some('?') => self.start_query(),
            Some('#') => self.start_fragment(),
            Some(_) => {
                self.url.query = None;
                if self.is_at_drive_letter() {
                    self.parts().clear();
                } else {
                    self.shorten();
                }
                self.again(State::Path)
            }
            None => Step::Next,
        }
    }

    fn file_slash(&mut self, c: Option<char>) -> Step {
        if matches!(c, Some('/' | '\\')) {
            return self.next(State::FileHost);
        }
        if let Some(base) = self.base.filter(|base| base.scheme == FILE) {
            self.url.host.clone_from(&base.host);
            if let Path::Parts(parts) = &base.path
                && let Some(drive) = parts.first().filter(|part| is_drive_letter(part) && part.ends_with(':'))
                && !self.is_at_drive_letter()
            {
                self.parts().push(drive.clone());
            }
        }
        self.again(State::Path)
    }

    fn file_host(&mut self, c: Option<char>) -> Step {
        if !matches!(c, None | Some('/' | '\\' | '?' | '#')) {
            self.buffer.extend(c);
            return Step::Next;
        }
        if self.change.is_none() && is_drive_letter(&self.buffer) {
            // The letter is the first part of the path, which goes on with the buffer.
            return self.again(State::Path);
        }
        let host = if self.buffer.is_empty() {
            Host::Empty
        } else {
            match Host::parse(&self.buffer, self.url.is_special()) {
                Some(Host::Domain(domain)) if domain == "localhost" => Host::Empty,
                Some(host) => host,
                None => return Step::Failure,
            }
        };
        self.url.host = Some(host);
        self.buffer.clear();
        if self.change.is_some() { Step::Done } else { self.again(State::PathStart) }
    }

    fn path_start(&mut self, c: Option<char>) -> Step {
        if self.url.is_special() {
            return if self.is_slash(c) { self.next(State::Path) } else { self.again(State::Path) };
        }
        match c {
            Some('?') if self.change.is_none() => self.start_query(),
            Some('#') if self.change.is_none() => self.start_fragment(),
            Some('/') => self.next(State::Path),
            Some(_) => self.again(State::Path),
            None => {
                if self.change.is_some() && self.url.host.is_none() {
                    self.parts().push(String::new());
                }
                Step::Next
            }
        }
    }

    fn path(&mut self, c: Option<char>) -> Step {
        let is_slash = self.is_slash(c);
        let is_end = c.is_none() || is_slash || (self.change.is_none() && matches!(c, Some('?' | '#')));
        if !is_end {
            if let Some(c) = c {
                push(&mut self.buffer, c, PATH);
            }
            return Step::Next;
        }
        let mut part = std::mem::take(&mut self.buffer);
        if is_double_dot(&part) {
            self.shorten();
            if !is_slash {
                self.parts().push(String::new());
            }
        } else if is_single_dot(&part) {
            if !is_slash {
                self.parts().push(String::new());
            }
        } else {
            if self.url.scheme == FILE && self.parts().is_empty() && is_drive_letter(&part) {
                part.replace_range(1.., ":");
            }
            self.parts().push(part);
        }
        match c {
            Some('?') => self.start_query(),
            Some('#') => self.start_fragment(),
            _ => Step::Next,
        }
    }

    fn opaque_path(&mut self, c: Option<char>) -> Step {
        match c {
            Some('?') => return self.start_query(),
            Some('#') => return self.start_fragment(),
            _ => {}
        }
        let is_last = matches!(self.rest().first(), Some('?' | '#'));
        if let (Some(c), Path::Opaque(path)) = (c, &mut self.url.path) {
            if c == ' ' && is_last {
                path.push_str("%20");
            } else {
                push(path, c, CONTROL);
            }
        }
        Step::Next
    }

    fn query(&mut self, c: Option<char>) -> Step {
        if c.is_some() && (self.change.is_some() || c != Some('#')) {
            self.buffer.extend(c);
            return Step::Next;
        }
        let set = if self.url.is_special() { SPECIAL_QUERY } else { QUERY };
        let text = encoded(&std::mem::take(&mut self.buffer), set);
        if let Some(query) = &mut self.url.query {
            query.push_str(&text);
        }
        if c.is_some() { self.start_fragment() } else { Step::Next }
    }

    fn fragment(&mut self, c: Option<char>) -> Step {
        if let (Some(c), Some(fragment)) = (c, &mut self.url.fragment) {
            push(fragment, c, FRAGMENT);
        }
        Step::Next
    }
}
