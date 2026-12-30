//! `URLPattern` against the Web Platform Tests (021 SC-001).

mod support;

use rt_json_core::Value;
use rt_regex::Regex;
use rt_std_web::url::{Part, Url};
use rt_std_web::url_pattern::{Compiled, Component, Init, Input, compile, is_case_ignored, texts};
use support::{cases, field, json};

const fn name(component: Component) -> &'static str {
    match component {
        Component::Protocol => "protocol",
        Component::Username => "username",
        Component::Password => "password",
        Component::Hostname => "hostname",
        Component::Port => "port",
        Component::Pathname => "pathname",
        Component::Search => "search",
        Component::Hash => "hash",
    }
}

/// The parts that keep a part of a pattern from coming from the base URL.
fn earlier(component: Component) -> &'static [&'static str] {
    match component {
        Component::Protocol | Component::Username | Component::Password => &[],
        Component::Hostname => &["protocol"],
        Component::Port => &["protocol", "hostname"],
        Component::Pathname => &["protocol", "hostname", "port"],
        Component::Search => &["protocol", "hostname", "port", "pathname"],
        Component::Hash => &["protocol", "hostname", "port", "pathname", "search"],
    }
}

fn init(object: &Value) -> Init {
    let mut init = Init::default();
    init.base = field(object, "baseURL").map(str::to_owned);
    for component in Component::ALL {
        if let Some(text) = field(object, name(component)) {
            init.set(component, text.to_owned());
        }
    }
    init
}

/// The arguments of a constructor or of a method.
struct Arguments {
    text: Option<String>,
    init: Init,
    base: Option<String>,
    ignores_case: bool,
}

impl Arguments {
    fn of(list: &[Value]) -> Self {
        let first = list.first();
        let text = first.and_then(Value::as_str).map(str::to_owned);
        Self {
            init: first.filter(|_| text.is_none()).map(init).unwrap_or_default(),
            text,
            base: list.get(1).and_then(Value::as_str).map(str::to_owned),
            ignores_case: list
                .iter()
                .skip(1)
                .any(|value| value.get("ignoreCase").and_then(Value::as_bool) == Some(true)),
        }
    }

    /// Nothing for parts with a base apart, which the program refuses.
    fn input(&self) -> Option<Input<'_>> {
        match &self.text {
            Some(text) => Some(Input::Text(text, self.base.as_deref())),
            None if self.base.is_some() => None,
            None => Some(Input::Init(&self.init)),
        }
    }
}

fn is_empty(case: &Value, component: Component) -> bool {
    let list = case.get("exactly_empty_components").and_then(Value::as_array);
    list.is_some_and(|list| list.iter().any(|value| value.as_str() == Some(name(component))))
}

/// The pattern that a case expects of a part, as `urlpatterntests.js` finds it.
fn expected_pattern(case: &Value, given: &Arguments, component: Component) -> String {
    if let Some(text) = case.get("expected_obj").and_then(|object| field(object, name(component))) {
        return text.to_owned();
    }
    if is_empty(case, component) {
        return String::new();
    }
    if let Some(text) = given.init.get(component).filter(|text| !text.is_empty()) {
        return text.to_owned();
    }
    let has_earlier = Component::ALL
        .into_iter()
        .any(|other| earlier(component).contains(&name(other)) && given.init.get(other).is_some());
    let base = given.init.base.as_deref().or(given.base.as_deref()).and_then(|base| Url::parse(base, None));
    let (Some(base), false) = (base, has_earlier) else { return "*".to_owned() };
    match component {
        Component::Protocol => base.part(Part::Protocol).trim_end_matches(':').to_owned(),
        Component::Username | Component::Password => "*".to_owned(),
        Component::Hostname => base.part(Part::Hostname),
        Component::Port => base.part(Part::Port),
        Component::Pathname => base.part(Part::Pathname),
        Component::Search => base.part(Part::Search).trim_start_matches('?').to_owned(),
        Component::Hash => base.part(Part::Hash).trim_start_matches('#').to_owned(),
    }
}

/// The groups of a match, each with its name.
type Groups = Vec<(String, Option<String>)>;

fn run(compiled: &Compiled, flags: &str, text: &str) -> Option<Groups> {
    let regex = Regex::with_flags(&compiled.regex, flags).unwrap();
    let found = regex.find(text)?;
    let group = |at: usize| found.group(at + 1).map(|range| text[range].to_owned());
    Some(compiled.names.iter().enumerate().map(|(at, name)| (name.clone(), group(at))).collect())
}

/// What a case expects of the text of a part and of its groups.
fn expected_match(case: &Value, component: Component) -> (String, Groups) {
    let Some(expected) = case.get("expected_match").and_then(|object| object.get(name(component))) else {
        let groups = if is_empty(case, component) { vec![] } else { vec![("0".to_owned(), Some(String::new()))] };
        return (String::new(), groups);
    };
    let groups = expected.get("groups").and_then(Value::as_object).unwrap();
    let groups = groups.iter().map(|(name, value)| ((*name).to_string(), value.as_str().map(str::to_owned)));
    (field(expected, "input").unwrap().to_owned(), groups.collect())
}

fn check(case: &Value, wrong: &mut Vec<String>) {
    let list = |name: &str| case.get(name).and_then(Value::as_array).map(<[_]>::to_vec).unwrap_or_default();
    let given = Arguments::of(&list("pattern"));
    let mut tell = |what: String| wrong.push(format!("{:?}: {what}", case.get("pattern")));
    let compiled = given.input().and_then(|input| compile(input).ok());
    let is_error = field(case, "expected_obj") == Some("error");
    let compiled = match compiled {
        Some(compiled) if !is_error => compiled,
        None if is_error => return,
        other => return tell(format!("gives {other:?}")),
    };
    for (component, compiled) in Component::ALL.into_iter().zip(&compiled) {
        let expected = expected_pattern(case, &given, component);
        if compiled.pattern != expected {
            tell(format!("{component:?} is {:?} and not {expected:?}", compiled.pattern));
        }
    }
    let inputs = Arguments::of(&list("inputs"));
    let texts = inputs.input().and_then(texts);
    if field(case, "expected_match") == Some("error") {
        assert!(inputs.input().is_none(), "the program refuses it before");
        return;
    }
    let found: Option<Vec<Groups>> = texts.as_ref().and_then(|texts| {
        let parts = Component::ALL.into_iter().zip(&compiled).zip(texts);
        parts
            .map(|((component, compiled), text)| {
                run(compiled, if given.ignores_case && is_case_ignored(component) { "vi" } else { "v" }, text)
            })
            .collect()
    });
    let is_match = case.get("expected_match").is_some_and(|value| value.as_object().is_some());
    let (Some(found), Some(texts), true) = (&found, texts, is_match) else {
        if found.is_some() != is_match {
            tell(format!("{:?} gives {found:?}", case.get("inputs")));
        }
        return;
    };
    for ((component, mut groups), text) in Component::ALL.into_iter().zip(found.clone()).zip(texts) {
        let (input, mut expected) = expected_match(case, component);
        groups.sort();
        expected.sort();
        if (&text, &groups) != (&input, &expected) {
            tell(format!("{component:?} gives {text:?} {groups:?} and not {input:?} {expected:?}"));
        }
    }
}

#[test]
fn the_platform_tests_of_patterns() {
    let tests = json(include_str!("data/wpt/urlpatterntestdata.json"));
    let mut wrong = Vec::new();
    for case in cases(&tests) {
        check(case, &mut wrong);
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_wrong_pattern_says_why() {
    let why = |text: &str| compile(Input::Text(text, None)).unwrap_err().to_string();
    assert_eq!(why("/a"), "The pattern has no scheme and there is no base URL");
    assert_eq!(why("https://a.b/(\u{f1})"), "A regular expression of the pattern is not complete");
    assert_eq!(why("https://a.b/{a"), "A group of the pattern has no closing brace");
    assert_eq!(why("https://a.b/:x/:x"), "Two groups of the pattern have the same name");
}
