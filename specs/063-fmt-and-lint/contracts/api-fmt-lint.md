# Contract: `rt fmt` and `rt lint`

The commands and every lint rule with its severity.

### `rt fmt`

```ts
rt fmt [paths…] [--check] [--stdin]
```

Formats `.ts` and `.tsx` files with the single style of D-032; `--check` lists unformatted files and exits 1; idempotent.
A path is a file or a folder; without one, the command formats the project. Files whose name starts with a dot, `target`,
`node_modules` and `.d.ts` files inside a folder are left out. `--stdin` reads one file from the standard input and writes
it to the standard output; the one path it admits gives the name, whose extension says whether the file has JSX. A file
with a syntax error stays as it is, its errors are printed, and the command exits 1 after it formats the others.

The style has these rules:

- The layout depends on the program, on its comments and on its blank lines. A line break of the source changes nothing,
  except after a decorator, where the next line stays the next line.
- Two spaces of indentation, double quotes, a semicolon at the end of each statement, 100 columns, and a trailing comma in
  a list that takes several lines.
- A list goes on one line when it fits and one item per line otherwise. A list of numbers fills its lines. The last
  argument of a call opens on the line of the call when it is a function, an object or an array.
- An operator stays at the end of the line it breaks. A chain of two calls or more breaks before its dots.
- Imports at the top of a file go in four groups with a blank line between them: `rt:*`, `crate:*`, packages and relative
  paths, each sorted by its path. The names of an import keep their order. An import without names and a comment with blank
  lines around it stay in their place, and the imports on each side are sorted apart.
- One blank line at most, and none at the start or the end of a block.
- Parentheses are kept as they are written, none added and none removed. Empty statements and empty members are removed.
- The text of strings, templates and comments never changes, so a long one passes the 100 columns.
- Lines end in a line feed, and the file ends in one. A byte order mark is kept.

The command parses its own output and writes it only when the program and the comments are the same as in the source.

### `rt lint`

```ts
rt lint [paths…] [--fix] [--format text|json|sarif] [--deny-warnings]
```

Runs the rules below on the typed IR; findings use the diagnostic format of 016; `--fix` applies machine-applicable fixes.

### `lint::unused-variable`

```ts
severity: error
```

A local binding never read; prefix with `_` to keep it.

### `lint::unused-import`

```ts
severity: error
```

An import never used; removed by `rt fix`.

### `lint::unused-export`

```ts
severity: warning
```

An export of an application module (not a package) never imported.

### `lint::unreachable`

```ts
severity: error
```

Code after `return`, `throw`, `break` or `continue`.

### `lint::floating-promise`

```ts
severity: error
```

A promise neither awaited, returned, stored nor passed to `ctx.waitUntil`.

### `lint::await-in-loop`

```ts
severity: warning
```

Sequential `await` inside a loop over independent items; suggests `Promise.all`.

### `lint::shadowing`

```ts
severity: warning
```

A binding that shadows another of the same function.

### `lint::no-console`

```ts
severity: warning
```

`console` in application code outside `src/main.ts` and scripts; suggests `rt:log`.

### `lint::unsafe-html`

```ts
severity: error
```

`unsafeHTML` with a non-constant argument (042).

### `lint::csrf-off`

```ts
severity: error
```

An action with `csrf: false` (044).

### `lint::static-nonce`

```ts
severity: error
```

An AEAD call with a constant nonce (046).

### `lint::metric-cardinality`

```ts
severity: warning
```

A metric label taken from request data (053).

### `lint::blocking-call`

```ts
severity: error
```

A known blocking native call outside `blocking` code (060).

### `lint::secret-literal`

```ts
severity: error
```

A string literal that looks like a secret (high entropy assigned to `key`, `secret`, `token`, `password`).

### `lint::sql-select-star`

```ts
severity: warning
```

`select *` in a typed query: columns may change; list them.

### `lint::eq-null`

```ts
severity: warning
```

`== null` where `=== null` or `=== undefined` is meant.

### `lint::number-for-index`

```ts
severity: warning
```

A `number` parameter named like an index or count (`i`, `index`, `count`, `len`) in a public function; suggests `i64` or `i32`.

### `lint::money-float`

```ts
severity: error
```

A variable or field named like money (`price`, `amount`, `total`, `importe`, `precio`) typed `number`; suggests `decimal` (section 3.2).

### `lint::catch-ignore`

```ts
severity: error
```

An empty `catch` block (common rules: errors are never swallowed).

### `lint::todo-comment`

```ts
severity: error
```

`TODO`, `FIXME` or `XXX` comments (common rules: nothing deferred).

### `lint::test-skip`

```ts
severity: error
```

Any attempt to skip a test (055).

### `lint::disable-comment`

```ts
severity: error
```

A comment that tries to silence a rule or the checker (`eslint-disable`, `@ts-ignore`, `@ts-nocheck`, `@ts-expect-error`); a finding is fixed at its cause.

### `lint::doc-prose`

```ts
severity: warning
```

A doc comment with signs of the prose rules (062).

### `lint::a11y-img-alt`

```ts
severity: error
```

`<img>`, `Image` and `<area>` need `alt` (empty for decorative images).

### `lint::a11y-label`

```ts
severity: error
```

Form controls need a `<label>`, `aria-label` or `aria-labelledby`.

### `lint::a11y-accessible-name`

```ts
severity: error
```

Buttons and links need text or an accessible name.

### `lint::a11y-click-events`

```ts
severity: error
```

`onClick` on a non-interactive element needs a role, `tabIndex` and a key handler.

### `lint::a11y-aria-valid`

```ts
severity: error
```

ARIA attributes and roles must exist and match the element.

### `lint::a11y-heading-order`

```ts
severity: warning
```

Heading levels do not skip within a component tree.

### `lint::a11y-tabindex-positive`

```ts
severity: error
```

`tabIndex` greater than 0.

### `lint::a11y-autofocus`

```ts
severity: warning
```

`autoFocus` moves focus without the user asking.

### `lint::a11y-media-captions`

```ts
severity: warning
```

`<video>` and `<audio>` need a captions track.

### `lint::a11y-html-lang`

```ts
severity: error
```

The root layout's `<html>` needs `lang`.

### `lint::seo-title-length`

```ts
severity: warning
```

A page title over 60 characters (068).

### `lint::sql-unchecked`

```ts
severity: warning
```

A query with run-time fragments that `rt sql prepare` cannot check (036).

### `lint::unauthorized-action`

```ts
severity: warning
```

A server function that reads the session but calls no `authorize` (047).

### `lint::draft-mode-unprotected`

```ts
severity: error
```

A route that enables draft mode without an authorization check (066).

### `lint::regex-redos`

```ts
severity: warning
```

A regular expression with nested or overlapping quantifiers that can backtrack exponentially (D-054).
