# Data model: 003 Strict language

## Suite entry

| Field | Rule |
| --- | --- |
| Accepted program | `accepted/<row-id>.ts`, a program with `main` that prints its results |
| Expected output | `accepted/<row-id>.out`, produced by the reference engine of 020 and committed |
| Rejected program | `rejected/<code>.ts`, the smallest program that triggers the code |
| Expected diagnostic | `rejected/<code>.expected`, the exact text of 016's format |
| Fixed program | `rejected/<code>.fixed.ts`, the rewrite applied; must compile |
| Milestone | First line comment `// milestone: M0` |
| Reached milestone | `crates/rtc-tests/strict/MILESTONE`, the milestone the compiler has reached; the runner runs the programs up to it and lists the later ones with their milestone, and a program without its milestone line fails |

## Row ids

`<table>-<slug>`, for example `accepted-discriminated-unions`, `limited-object-spread`. Rejected programs are named by
their code without the `strict::` prefix.
