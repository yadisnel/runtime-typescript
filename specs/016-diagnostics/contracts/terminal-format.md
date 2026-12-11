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
