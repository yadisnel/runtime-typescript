# Research: 021 Web standards

## R1. Web Platform Tests as the oracle

- Decision: the WPT suites of these interfaces at a pinned commit (BSD-3-Clause), run through an rt test harness that
  implements `testharness.js` assertions in rt.
- Reason: they define conformance for the web standards the way test262 does for the language.

## R2. Own URL parser

- Decision: a WHATWG URL parser in Rust in `rt-std-web`.
- Reason: it is on every request path; the standard's state machine is fully specified and tested by WPT.
