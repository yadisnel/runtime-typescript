# Contract: terminal format

```text
error[strict::dynamic-key]: dynamic key access on an object
  --> src/routes/stats.ts:14:13
   |
14 |   const n = counters[route];
   |             ^^^^^^^^^^^^^^^ the type of 'counters' has no fixed shape for a key of type 'string'
   |
   = help: use a typed map
   |   import { HashMap } from "rt:collections";
   |   const counters = new HashMap<string, i64>();
```

- First line: severity, code in brackets, message.
- `-->` line: path relative to the project root, line and column from 1.
- Notes start with `= note:`; help with `= help:`.
- A span of several lines has carets to the end of its first line and a bar beside the others, down to its last. Its
  first four lines and its last are shown:

```text
error[type::a]: m
 --> src/a.ts:1:11
  |
1 |   const a = {
  |             ^
2 | |   x: 1,
3 | | };
  | |_^ this object
```

- Other places are underlined with `-`. Lines that do not follow each other are joined by `...`. Another file starts
  with `:::` and its path, and a file outside the project says where it comes from: `(in rt:collections)`,
  `(in dependency acme/x)`.
- A tab takes four columns and a wide character two. Control characters are printed as U+FFFD.
- The rewrite shows the lines the edits leave; those of another file come after its path.
- A file shows 100 diagnostics: its errors first, and its warnings in the places left.
- After the diagnostics, a file with more than 100 has `note: 23 more diagnostics in this file are not shown`, and the
  last line counts what was found: `2 errors, 1 warning`.
