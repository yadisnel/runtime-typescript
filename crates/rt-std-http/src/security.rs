//! The headers of an answer that protect its reader (`securityHeaders`, `[security]`). The server adds the ones
//! that the program has not written, also to its own answers.

use rt_http_proto::server::Response;

const FRAME: &str = "x-frame-options";
const POLICY: &str = "content-security-policy";
/// The part of a policy that says which pages may have the answer in a frame.
const ANCESTORS: &str = "frame-ancestors";
const HSTS: &str = "strict-transport-security";
/// What stands in a policy for the nonce of the request, and the source that has it.
const NONCE: &str = "{nonce}";
const NONCE_SOURCE: &str = " 'nonce-{nonce}'";
/// Where the program has the origin of the CDN that serves its assets.
const CDN: &str = "build.assets.cdn";
const USUAL_FRAME: &str = "SAMEORIGIN";
/// A year, in microseconds.
const USUAL_HSTS: u64 = 365 * 24 * 3_600 * 1_000_000;
/// Those that `rt.toml` does not change one by one.
const FIXED: [(&str, &str); 3] = [
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "strict-origin-when-cross-origin"),
    ("cross-origin-opener-policy", "same-origin"),
];
/// How a setting says that its protection is off.
const OFF: &str = "false";

/// The policy of the answers that have none.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Policy {
    Off,
    /// The one of this file.
    Usual(String),
    /// The one of the project.
    Own(String),
}

/// What the policy of an answer lets run where it has the nonce of the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allowed<'a> {
    /// Nothing.
    Nothing,
    /// What has this nonce.
    Nonce(&'a str),
    /// What a page of the build has, by its sources.
    Sources {
        /// The nonce of what the request adds to a shell.
        nonce: Option<&'a str>,
        /// Those of its scripts.
        scripts: &'a [String],
        /// Those of its styles.
        styles: &'a [String],
    },
}

impl<'a> From<Option<&'a str>> for Allowed<'a> {
    fn from(nonce: Option<&'a str>) -> Self {
        nonce.map_or(Self::Nothing, Self::Nonce)
    }
}

impl Allowed<'_> {
    /// The policy `policy`, which has the place of a nonce, for the answer.
    fn written(self, policy: &str) -> String {
        let (nonce, scripts, styles) = match self {
            Self::Nonce(nonce) => return policy.replace(NONCE, nonce),
            Self::Nothing => return policy.replace(NONCE_SOURCE, ""),
            Self::Sources { nonce, scripts, styles } => (nonce, scripts, styles),
        };
        let directives = policy.split(';').map(|directive| {
            let name = directive.split_ascii_whitespace().next().unwrap_or_default().to_ascii_lowercase();
            // Without a directive of their own, scripts and styles go by `default-src`.
            let (of_scripts, of_styles): (&[String], &[String]) = match name.as_str() {
                "default-src" => (scripts, styles),
                name if name.starts_with("style-src") => (&[], styles),
                _ => (scripts, &[]),
            };
            let mut allowed = nonce.map(|nonce| NONCE_SOURCE.replace(NONCE, nonce)).unwrap_or_default();
            for source in of_scripts.iter().chain(of_styles) {
                allowed.push(' ');
                allowed.push_str(source);
            }
            directive.replace(NONCE_SOURCE, &allowed)
        });
        directives.collect::<Vec<String>>().join(";")
    }
}

/// Which pages may have an answer in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Frame {
    /// Any.
    Off,
    /// Those that `X-Frame-Options` says with this value.
    Word(String),
    /// Those of the site and of these origins, which only a policy can say.
    Origins(String),
}

/// What a server adds to its answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Security {
    is_on: bool,
    policy: Policy,
    frame: Frame,
    /// The seconds that a browser asks for the site only through TLS.
    hsts: Option<u64>,
}

impl Default for Security {
    fn default() -> Self {
        Self::of(|_| None)
    }
}

impl Security {
    /// What the keys `security.*` of `rt.toml` set, whose values `text` gives, over the usual ones.
    pub fn of<'t>(text: impl Fn(&str) -> Option<&'t str>) -> Self {
        let is_off = |key| text(key) == Some(OFF);
        let policy = match text("security.csp") {
            None => Policy::Usual(usual_policy(text(CDN))),
            Some(OFF) => Policy::Off,
            Some(own) => Policy::Own(own.to_owned()),
        };
        let frame = match text("security.frame") {
            None => Frame::Word(USUAL_FRAME.to_owned()),
            Some(OFF) => Frame::Off,
            Some(origins) if origins.contains("://") => Frame::Origins(origins.replace(',', " ")),
            Some(word) => Frame::Word(word.to_ascii_uppercase()),
        };
        let hsts = text("security.hsts").and_then(|time| time.parse().ok()).unwrap_or(USUAL_HSTS);
        Self {
            is_on: !is_off("security.headers"),
            policy,
            frame,
            hsts: (!is_off("security.hsts")).then_some(hsts / 1_000_000),
        }
    }

    /// The keys of `rt.toml` that turn a protection off.
    #[must_use]
    pub fn disabled(&self) -> Vec<&'static str> {
        if !self.is_on {
            return vec!["security.headers"];
        }
        let all = [
            (self.policy == Policy::Off, "security.csp"),
            (self.frame == Frame::Off, "security.frame"),
            // With a time of 0 a browser forgets what it knew.
            (self.hsts.is_none_or(|seconds| seconds == 0), "security.hsts"),
        ];
        all.into_iter().filter(|(is_off, _)| *is_off).map(|(_, key)| key).collect()
    }

    /// Adds to `answer` the headers that it does not have. One that the program gives without a value is one that it does
    /// not want. `allowed` is the nonce of the request, when its program has asked for it, or what a page of the build
    /// has, and `is_tls` says whether the client came through TLS.
    pub fn protect(&self, answer: &mut Response, is_tls: bool, allowed: Allowed<'_>) {
        self.add(answer, is_tls, true);
        Self::finish(answer, is_tls, allowed);
    }

    /// The same for an answer of another server, whose pages may load what the usual policy of this file does not allow:
    /// of the policies it gets only the one of the project.
    pub fn protect_elsewhere(&self, answer: &mut Response, is_tls: bool) {
        self.add(answer, is_tls, false);
        Self::finish(answer, is_tls, Allowed::Nothing);
    }

    fn finish(answer: &mut Response, is_tls: bool, allowed: Allowed<'_>) {
        answer.headers.retain(|(name, value)| !is_unwanted(name, value, is_tls));
        for (name, value) in &mut answer.headers {
            if name.eq_ignore_ascii_case(POLICY) && value.contains(NONCE) {
                *value = allowed.written(value);
            }
        }
    }

    /// Adds what `answer` does not have; the usual policy only when `has_usual`.
    fn add(&self, answer: &mut Response, is_tls: bool, has_usual: bool) {
        if !self.is_on {
            return;
        }
        for (name, value) in FIXED {
            put(answer, name, || value.to_owned());
        }
        // What the program says of an answer goes before the origins of the project.
        let origins = match &self.frame {
            Frame::Origins(origins) if value_of(answer, FRAME).is_none() => Some(origins),
            _ => None,
        };
        if let Frame::Word(word) = &self.frame {
            put(answer, FRAME, || word.clone());
        }
        if let Some(seconds) = self.hsts.filter(|_| is_tls) {
            put(answer, HSTS, || format!("max-age={seconds}"));
        }
        let ancestors = ancestors(value_of(answer, FRAME));
        match &self.policy {
            Policy::Usual(usual) if has_usual => put(answer, POLICY, || format!("{usual}{ancestors}")),
            Policy::Off | Policy::Usual(_) => {}
            Policy::Own(own) => put(answer, POLICY, || own.clone()),
        }
        let has_ancestors = answer
            .headers
            .iter()
            .any(|(name, value)| name.eq_ignore_ascii_case(POLICY) && value.to_ascii_lowercase().contains(ANCESTORS));
        if let Some(origins) = origins.filter(|_| !has_ancestors) {
            // A browser asks every policy of an answer, so the other one stays as it is.
            answer.headers.push((POLICY.to_owned(), format!("{ANCESTORS} 'self' {origins}")));
        }
    }
}

/// The policy of an answer without another, before its `frame-ancestors`. The assets may come from `cdn` too. A nonce
/// says nothing of the `style` of an element, which can only change that element.
fn usual_policy(cdn: Option<&str>) -> String {
    let cdn = cdn.map(|cdn| format!(" {cdn}")).unwrap_or_default();
    let others = if cdn.is_empty() { String::new() } else { format!(" font-src 'self'{cdn}; media-src 'self'{cdn};") };
    format!(
        "default-src 'self'; script-src 'self'{cdn} 'nonce-{{nonce}}'; style-src 'self'{cdn} 'nonce-{{nonce}}'; \
         style-src-attr 'unsafe-inline'; img-src 'self'{cdn} data:;{others} object-src 'none'; base-uri 'self'"
    )
}

fn is_protection(name: &str) -> bool {
    [FRAME, POLICY, HSTS].into_iter().chain(FIXED.map(|(own, _)| own)).any(|own| own.eq_ignore_ascii_case(name))
}

/// Whether a header is not for the client: one without a value, or the one of TLS on a connection without it (RFC 6797,
/// section 7.2).
fn is_unwanted(name: &str, value: &str, is_tls: bool) -> bool {
    is_protection(name) && value.is_empty() || !is_tls && name.eq_ignore_ascii_case(HSTS)
}

fn value_of<'a>(answer: &'a Response, name: &str) -> Option<&'a str> {
    answer.headers.iter().find(|(own, _)| own.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
}

/// Adds a header, unless `answer` has it.
fn put(answer: &mut Response, name: &str, value: impl FnOnce() -> String) {
    if value_of(answer, name).is_none() {
        answer.headers.push((name.to_owned(), value()));
    }
}

/// The part of the policy that says what `X-Frame-Options` does. The browsers that know it ignore the header.
fn ancestors(frame: Option<&str>) -> &'static str {
    match frame {
        Some(frame) if frame.eq_ignore_ascii_case("DENY") => "; frame-ancestors 'none'",
        Some(frame) if frame.eq_ignore_ascii_case(USUAL_FRAME) => "; frame-ancestors 'self'",
        _ => "",
    }
}
