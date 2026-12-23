# Research: 023 `rt:collections`

## R1. Swiss tables

- Decision: groups of 8 control bytes in a word of 64 bits, compared with whole-word operations, as Rust's `hashbrown`
  does on machines without SSE2. The entries are in lists apart, in the order they were added.
- Reason: the fastest known open-addressing layout for lookups that `std/` can write in TypeScript, which has no vector
  types. An array of the language has no gaps, so an empty slot would need a value of `K` and `V`. A list without gaps
  also makes a walk read only the entries.
