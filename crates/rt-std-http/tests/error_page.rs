//! The answers of a development build to the requests that fail (005 FR-016).

use rt_abi::request_entry::Failure;
use rt_http_proto::server::Response;
use rt_std_http::error_page::answer;

const STACK: &str = "TypeError: no <b> & \"c\"\n    at f (src/main.ts:3:9)\n    at g (src/main.ts:8:1)";
const BROWSER: &str = "text/html,application/xhtml+xml,*/*;q=0.8";

fn failed() -> Failure {
    Failure::of_program(STACK.to_owned())
}

fn body(answer: &Response) -> &str {
    std::str::from_utf8(&answer.body).expect("a text")
}

fn header<'a>(answer: &'a Response, name: &str) -> Vec<&'a str> {
    answer.headers.iter().filter(|(own, _)| own == name).map(|(_, value)| value.as_str()).collect()
}

#[test]
fn a_program_that_asks_gets_a_problem_with_the_stack() {
    for accept in ["", "*/*", "application/json"] {
        let answer = answer(failed(), accept);
        assert_eq!((answer.status, header(&answer, "Content-Type")), (500, vec!["application/problem+json"]));
        assert_eq!(
            body(&answer),
            r#"{"type":"about:blank","title":"Internal Server Error","status":500,"detail":"TypeError: no <b> & \"c\"","stack":"    at f (src/main.ts:3:9)\n    at g (src/main.ts:8:1)"}"#
        );
    }
}

#[test]
fn a_browser_gets_a_page_whose_texts_are_no_markup() {
    for accept in [BROWSER, "application/json, Text/HTML"] {
        let answer = answer(failed(), accept);
        assert_eq!((answer.status, header(&answer, "Content-Type")), (500, vec!["text/html; charset=utf-8"]));
        assert_eq!(header(&answer, "Content-Security-Policy").len(), 1);
        let page = body(&answer);
        assert!(page.contains("<h1>TypeError: no &lt;b&gt; &amp; \"c\"</h1>"), "{page}");
        assert!(page.contains("<pre>    at f (src/main.ts:3:9)\n    at g (src/main.ts:8:1)</pre>"), "{page}");
    }
}

#[test]
fn an_error_without_calls_has_only_its_message() {
    let answer = answer(Failure::of_program("Error: two\nlines".to_owned()), "");
    assert!(body(&answer).ends_with(r#""detail":"Error: two\nlines","stack":""}"#), "{}", body(&answer));
}

#[test]
fn an_error_of_the_client_is_that_of_any_build() {
    let refused = Failure { status: 404, detail: "none".to_owned(), headers: Vec::new(), stack: String::new() };
    let answer = answer(refused, BROWSER);
    assert_eq!(header(&answer, "Content-Type"), ["application/problem+json"]);
    assert!(body(&answer).ends_with(r#""status":404,"detail":"none"}"#), "{}", body(&answer));
}
