# Data model: 003 Strict language

## Suite entry

| Field | Rule |
| --- | --- |
| Accepted program | `accepted/<row-id>.ts`, a program with `main` that prints its results |
| Expected output | `accepted/<row-id>.out`, produced by the reference engine of 020 and committed: `cargo xtask strict-suite --record` emits the program with the pinned TypeScript and runs it with the pinned Node.js as ES modules, with a resolve hook that gives a relative specifier without extension the rule of 006 FR-006 |
| Divergent program | A program whose leading comments say `// divergence: JD-NNN` (`docs/js-divergences.md`): its `.out` is what rt prints, written by hand, `--record` writes the engine's output to `<row-id>.js.out`, and the suite fails when the two are equal |
| Program of several modules | `accepted/<row-id>/main.ts` and its other modules, which go together to `src/`; its output is `accepted/<row-id>.out` |
| Rejected program | `rejected/<code>.ts`, the smallest program that triggers the code |
| Expected diagnostic | `rejected/<code>.expected`, the exact text of 016's format |
| Fixed program | `rejected/<code>.fixed.ts`, the rewrite applied; must compile. A rejected program or a rewrite of several modules is a folder (`rejected/<code>/`, `rejected/<code>.fixed/`) with its `main.ts`, and the diagnostic may point at any of its modules |
| Milestone | First line comment `// milestone: M0` |
| Reached milestone | `crates/rtc-tests/strict/MILESTONE`, the milestone the compiler has reached; the runner runs the programs up to it and lists the later ones with their milestone, and a program without its milestone line fails |

## Row ids

`<table>-<slug>`, for example `accepted-discriminated-unions`, `limited-object-spread`. Rejected programs are named by
their code without the `strict::` prefix.
