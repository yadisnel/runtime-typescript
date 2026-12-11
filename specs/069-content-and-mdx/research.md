# Research: 069 Content collections and MDX

## R1. Own Markdown parser

- Decision: a CommonMark parser in Rust written from the specification and its tests.
- Reason: MDX needs a parser that hands JSX to SWC; the spec tests define correctness.
