# Research: 016 Diagnostics

## R1. Format

- Decision: the rustc-like format of section 4.3.
- Reason: it is the format the design document shows, and developers read it well.

## R2. SARIF

- Decision: SARIF 2.1.0 output.
- Reason: GitHub code scanning reads it, so CI can annotate pull requests.

## R3. One page per code

- Decision: one Markdown file holds everything about a code, and the messages stay beside the checks.
- Reason: a message names types and variables that only the check knows, and most `type::` messages are those of the
  official compiler. A template in the catalogue would repeat them and could drift. The examples live in the page a
  developer reads, and a test compiles them.

## R4. `rt fix` checks what it makes

- Decision: the rewrites are made in memory, and one that gives a new error is left out by trying the halves of the set.
- Reason: whether `unknown` can replace an `any` depends on every use of the value. Checking the result answers that
  without a second set of rules, and the files on disk never hold a program worse than the one before.
