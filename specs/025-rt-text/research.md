# Research: 025 `rt:text`

## R1. DFA for simple patterns

- Decision: build-time DFA when the pattern has no backreference or lookaround.
- Reason: linear time, no backtracking, and the pattern is known at build time.
- The match is the one of ECMAScript. A state keeps the places of the pattern in the order in which `regress` tries them,
  which gives the end of the match; a second DFA reads backwards from there to its start. Both refuse the turn of a loop
  that reads nothing.
- Limits: 65,536 cells in each DFA (256 KiB), 255 classes of characters and 8,192 nodes with the counted loops written
  out. `regress` compiles a pattern over them.
- A third table reads the bytes of ASCII in pairs when it takes 64 KiB or less. Each read of a table waits for the one
  before it, so by single bytes a text that changes the state often stays near 0.5 GB/s. Measured on an Apple M-series
  core over 18 MB of prose, `\bzebra\b` goes from 0.54 to 1.08 GB/s and `\d{4}-\d{2}` from 2.71 to 4.24 GB/s. The
  measurement of SC-002 on x86-64 is that of T011.
