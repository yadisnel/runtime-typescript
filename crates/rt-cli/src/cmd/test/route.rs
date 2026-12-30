//! A request to the application of the project in the test server (064 FR-007): `rt_run_route` of `rt mcp` builds a program
//! that has the application and runs it with the request.

use std::time::Duration;

use rt_json_core::{Object, Value, parse, to_string};
use rt_mcp::project::RouteCall;

use super::program::route_program;
use super::records::MARK;
use super::runs::{self, Reader};
use crate::args::Invocation;
use crate::cmd::check::without_project;
use crate::cmd::project;

/// How long the application may be silent.
const PATIENCE: Duration = Duration::from_secs(30);

/// Keeps the answer among the lines that the application writes, and the other lines to say why there is none.
#[derive(Default)]
struct Answer {
    record: Option<Value>,
    output: String,
}

impl Reader for Answer {
    fn line(&mut self, line: &str) {
        let Some(json) = line.strip_prefix(MARK) else {
            self.output.push_str(line);
            self.output.push('\n');
            return;
        };
        let record = parse(json.as_bytes()).ok().filter(|record| record.get("status").is_some());
        self.record = record.or_else(|| self.record.take());
    }

    fn patience(&self) -> Duration {
        PATIENCE
    }
}

/// The request as the program reads it.
fn written(call: &RouteCall) -> String {
    let pair = |(name, value): &(String, String)| Value::Array(vec![name.as_str().into(), value.as_str().into()]);
    let mut request = Object::new();
    request.insert("method", call.method.as_str());
    request.insert("path", call.path.as_str());
    request.insert("body", call.body.as_deref().map_or(Value::Null, Value::from));
    request.insert("headers", Value::Array(call.headers.iter().map(pair).collect()));
    to_string(&Value::Object(request)).unwrap_or_default()
}

/// Sends `call` and gives the status, the headers and the body of the answer.
///
/// # Errors
///
/// What the compiler says, or why the application did not answer.
pub fn call(invocation: &Invocation, call: &RouteCall) -> Result<Value, String> {
    let project = project(invocation).map_err(|error| without_project(invocation, error).err)?;
    let executable = route_program(invocation, &project).map_err(|output| output.out + &output.err)?;
    let mut answer = Answer::default();
    let command = runs::command(&executable, &project.folder, &[&written(call)]);
    let ran = runs::run(command, &mut answer);
    let end = ran.map_err(|error| format!("cannot run `{}`: {error}", executable.display()))?;
    let output = answer.output.trim_end();
    let record = answer.record.ok_or_else(|| format!("the application gave no answer: {end}\n{output}"))?;
    let mut given = Object::new();
    for name in ["status", "headers", "body"] {
        given.insert(name, record.get(name).cloned().unwrap_or(Value::Null));
    }
    Ok(Value::Object(given))
}

#[cfg(test)]
mod tests {
    use super::{Answer, Reader as _, RouteCall, written};
    use rt_json_core::Value;

    #[test]
    fn the_request_is_one_argument() {
        let headers = vec![("a".to_owned(), "b".to_owned())];
        let call = RouteCall { method: "POST".to_owned(), path: "/x".to_owned(), body: Some("{}".to_owned()), headers };
        assert_eq!(written(&call), r#"{"method":"POST","path":"/x","body":"{}","headers":[["a","b"]]}"#);
        let call = RouteCall { method: "GET".to_owned(), path: "/".to_owned(), ..RouteCall::default() };
        assert_eq!(written(&call), r#"{"method":"GET","path":"/","body":null,"headers":[]}"#);
    }

    #[test]
    fn the_answer_is_found_among_the_lines_of_the_application() {
        let mut answer = Answer::default();
        for line in ["hello", "\u{1e}rt-test {\"kind\":\"answer\",\"status\":200}", "bye"] {
            answer.line(line);
        }
        assert_eq!(answer.output, "hello\nbye\n");
        assert_eq!(answer.record.and_then(|record| record.get("status").and_then(Value::as_i64)), Some(200));
    }
}
