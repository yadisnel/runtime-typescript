# Contract: syntax diagnostic codes

Each SWC error kind maps to one code. `SyntaxError::family` in `crates/rtc-swc/src/parser/error.rs` is an exhaustive
`match` over SWC's error enum, beside the message of each kind, so a kind without a family does not compile;
`crates/rtc-syntax/src/codes.rs` gives each family its code, and a test checks every code against this table.

| Code | Example message |
| --- | --- |
| `syntax::unexpected-token` | expected `)`, found `;` |
| `syntax::unterminated-string` | this string has no closing quote |
| `syntax::unterminated-template` | this template literal has no closing backtick |
| `syntax::unterminated-regex` | this regular expression has no closing `/` |
| `syntax::invalid-number` | `09.5` is not a valid number literal |
| `syntax::too-deep` | this code is nested more than 1,000 levels deep |
| `syntax::invalid-escape` | `\x4` is not a valid escape |
| `syntax::jsx-unclosed` | the `<div>` opened here is never closed |
| `syntax::jsx-mismatch` | `</span>` closes `<div>` |
| `syntax::reserved-word` | `enum` cannot be used as a name |
| `syntax::invalid-utf8` | the file is not valid UTF-8 at byte N |
| `syntax::too-large` | the file is larger than 4294967293 bytes |
| `syntax::invalid-json` | this file is not valid JSON: duplicate key at line 3, column 5 |
| `syntax::duplicate-declaration` | `x` is declared twice in this scope |
| `syntax::invalid-assignment-target` | cannot assign to this expression |
| `syntax::other` | the SWC message, for kinds the mapping marks as rare |
