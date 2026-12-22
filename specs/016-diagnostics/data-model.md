# Data model: 016 Diagnostics

A page of the catalogue is a Markdown file that starts with its fields between two lines `+++`: `severity` (`error`,
`warning` or `note`), `summary` (one sentence) and `help` (what to do, in general). The explanation follows, with two
code blocks marked `wrong` and `right`. In an example, a line `// src/a.ts` starts a file; without one, the example is
`src/main.ts`.

A diagnostic takes its severity and its help from the page of its code, and may carry a help of its own.
