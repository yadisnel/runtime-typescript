# Contract: JSON format

```json
{"code":"strict::dynamic-key","severity":"error","message":"dynamic key access on an object",
 "file":"src/routes/stats.ts","start":{"line":14,"column":13,"offset":312},"end":{"line":14,"column":28,"offset":327},
 "labels":[{"span":{"start":312,"end":327},"text":"the type of 'counters' has no fixed shape for a key of type 'string'"}],
 "help":"use a typed map","edits":[{"file":"src/routes/stats.ts","start":0,"end":0,"text":"import { HashMap } from \"rt:collections\";\n"}],
 "notes":[]}
```
