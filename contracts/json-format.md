# Contract: JSON format

```json
{"code":"strict::dynamic-key","severity":"error","message":"dynamic key access on an object",
 "file":"src/routes/stats.ts","start":{"line":14,"column":13,"offset":312},"end":{"line":14,"column":28,"offset":327},
 "labels":[{"span":{"start":312,"end":327},"text":"the type of 'counters' has no fixed shape for a key of type 'string'"}],
 "help":"use a typed map","edits":[{"file":"src/routes/stats.ts","start":0,"end":0,"text":"import { HashMap } from \"rt:collections\";\n"}],
 "notes":[]}
```

- `file`, `start` and `end` are missing in a diagnostic of the project as a whole, and `help` when there is none.
- Lines and columns count from 1, columns in UTF-16 units; offsets are bytes after a byte order mark.
- The first label is the text under the span, when it has one. A label in another file than the diagnostic's has a
  `file`.
- A file with more than 100 diagnostics ends with one line more:

```json
{"severity":"note","message":"3 more diagnostics in this file are not shown","file":"src/a.ts","hidden":3}
```
