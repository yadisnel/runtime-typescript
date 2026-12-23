# Analysis corpora

`escape-soundness/` holds the programs of 008 SC-003. Each `<name>.ts` breaks into its allocations in
`<name>.expected`, one line for each: the line of the program, what is made there and its region (`stack`, `arena`,
`heap`, or `both` for code that runs inside and outside requests). The server calls the function `fetch` that each one
exports. The test
`crates/rtc-analysis/tests/escape.rs` compares each program with its file.
