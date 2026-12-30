//! `cargo xtask advisory`: publishes a problem of rt itself as a security advisory of its repository, and says what goes in
//! the feed of the registry, which `rt audit` reads (056 FR-008).

use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};

use rt_json_core::{Value, parse, to_string};
use rt_names::{DEFAULT_REGISTRY, PRODUCT, RELEASES};
use rt_pkg::range::Requirement;
use rt_pkg::registry::Severity;
use rt_pkg::version::Version;

use crate::release::Publisher;

/// What the person writes to publish it.
const WORD: &str = "publish";
/// The most characters of a summary (GitHub).
const LONGEST_SUMMARY: usize = 1_024;

/// A problem of some versions of rt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Advisory {
    /// One line that says what it is.
    pub summary: String,
    /// What an attacker can do, and how to avoid it.
    pub description: String,
    /// The versions with the problem, as a requirement of `rt.toml`.
    pub affected: String,
    /// The first version without it.
    pub fixed: Option<String>,
    /// How serious it is.
    pub severity: Severity,
}

impl Advisory {
    /// The advisory that a file has.
    ///
    /// # Errors
    ///
    /// When the text is no JSON, or a field is missing or wrong.
    pub fn read(text: &str) -> Result<Self, String> {
        let value = parse(text.as_bytes()).map_err(|error| format!("it is no JSON: {error:?}"))?;
        let field = |name: &str| {
            let text = value.get(name).and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty());
            text.map(str::to_owned).ok_or_else(|| format!("it has no `{name}`"))
        };
        let (summary, description, affected) = (field("summary")?, field("description")?, field("affected")?);
        if summary.contains('\n') || summary.chars().count() > LONGEST_SUMMARY {
            return Err(format!("`summary` is one line of at most {LONGEST_SUMMARY} characters"));
        }
        if Requirement::parse(&affected).is_none() {
            return Err(format!("`affected` is not a requirement: `{affected}`"));
        }
        let fixed = if value.get("fixed").is_some() { Some(field("fixed")?) } else { None };
        if let Some(fixed) = fixed.as_ref().filter(|fixed| Version::parse(fixed).is_none()) {
            return Err(format!("`fixed` is not a version: `{fixed}`"));
        }
        let severity = field("severity")?;
        let severity = Severity::from_name(&severity).ok_or_else(|| format!("`{severity}` is not a severity"))?;
        Ok(Self { summary, description, affected, fixed, severity })
    }

    /// The body with which GitHub makes a draft of it.
    fn draft(&self) -> Result<String, String> {
        let text = |text: &str| Value::String(text.to_owned());
        let object = |fields: Vec<(&str, Value)>| Value::Object(fields.into_iter().collect());
        let package = object(vec![("ecosystem", text("other")), ("name", text(PRODUCT))]);
        let vulnerability = object(vec![
            ("package", package),
            ("vulnerable_version_range", text(&self.affected)),
            ("patched_versions", self.fixed.as_deref().map_or(Value::Null, text)),
            ("vulnerable_functions", Value::Null),
        ]);
        let body = object(vec![
            ("summary", text(&self.summary)),
            ("description", text(&self.description)),
            ("severity", text(self.severity.name())),
            ("vulnerabilities", Value::Array(vec![vulnerability])),
        ]);
        to_string(&body).map_err(|error| format!("cannot write JSON: {error:?}"))
    }

    /// What an administrator writes in the form of the registry.
    fn form(&self, page: &str) -> String {
        let mut out = format!("Write it in {DEFAULT_REGISTRY}/advisories/new for `rt audit`:\n");
        let _ = writeln!(out, "  package: {PRODUCT}\n  affected: {}", self.affected);
        if let Some(fixed) = &self.fixed {
            let _ = writeln!(out, "  fixed: {fixed}");
        }
        let _ = writeln!(out, "  severity: {}\n  description: {} {page}", self.severity.name(), self.summary);
        out
    }
}

/// Publishes `advisory` in GitHub after the person says so; gives what goes in the registry.
///
/// # Errors
///
/// When the person does not say so, or `gh` does not make the draft or does not publish it.
pub fn publish(advisory: &Advisory, publisher: &mut Publisher<'_>) -> Result<String, String> {
    let repository = RELEASES.trim_end_matches("/releases").trim_start_matches("https://github.com/");
    let Advisory { summary, affected, fixed, severity, .. } = advisory;
    let question = format!(
        "This publishes an advisory of {repository} for everybody:\n  {summary}\n  {}, in {affected}, corrected in {}\nWrite \
         `{WORD}` to go on: ",
        severity.name(),
        fixed.as_deref().unwrap_or("no version")
    );
    if (publisher.ask)(&question)?.trim() != WORD {
        return Err("nothing was published".to_owned());
    }
    let all = format!("repos/{repository}/security-advisories");
    let id = asked(publisher, &["--method", "POST", &all, "--input", "-", "--jq", ".ghsa_id"], &advisory.draft()?)
        .map_err(|why| format!("there is no draft: {why}"))?;
    let one = format!("{all}/{id}");
    let page = asked(publisher, &["--method", "PATCH", &one, "-f", "state=published", "--jq", ".html_url"], "")
        .map_err(|why| format!("{id} is still a draft: {why}"))?;
    Ok(format!("{page}\n{}", advisory.form(&page)))
}

/// What `gh api` answers with `body` on its input.
fn asked(publisher: &Publisher<'_>, arguments: &[&str], body: &str) -> Result<String, String> {
    let program = &publisher.program;
    let mut command = Command::new(program);
    command.arg("api").args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped());
    let failed = |error: std::io::Error| format!("`{program}` does not start: {error}");
    let mut child = command.spawn().map_err(failed)?;
    if let Some(mut input) = child.stdin.take() {
        // A `gh` that ends without reading says why with its status.
        let _ = input.write_all(body.as_bytes());
    }
    let output = child.wait_with_output().map_err(failed)?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if output.status.success() && !text.is_empty() { Ok(text) } else { Err(format!("`{program} api` failed")) }
}
