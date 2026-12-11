# Research: 025 `rt:text`

## R1. DFA for simple patterns

- Decision: build-time DFA when the pattern has no backreference or lookaround.
- Reason: linear time, no backtracking, and the pattern is known at build time.
