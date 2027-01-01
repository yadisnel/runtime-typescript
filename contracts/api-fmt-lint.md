# Contract: `rt fmt` and `rt lint`

The commands and every lint rule with its severity.

### `rt fmt`

```ts
rt fmt [paths…] [--check] [--stdin]
```

Formats `.ts` and `.tsx` files with the single style; `--check` lists unformatted files and exits 1; idempotent.
A path is a file or a folder; without one, the command formats the project. Files whose name starts with a dot, `target`,
`node_modules` and `.d.ts` files inside a folder are left out. `--stdin` reads one file from the standard input and writes
it to the standard output; the one path it admits gives the name, whose extension says whether the file has JSX. A file
with a syntax error stays as it is, its errors are printed, and the command exits 1 after it formats the others.

The style has these rules:

- The layout depends on the program, on its comments and on its blank lines. A line break of the source changes nothing,
  except after a decorator, where the next line stays the next line.
- Two spaces of indentation, a semicolon at the end of each statement, 100 columns, and a trailing comma in a list that
  takes several lines. The type arguments of a reference or of a call have none, because TypeScript refuses it
  (TS1009).
- A list goes on one line when it fits and one item per line otherwise. A list of numbers fills its lines. The last
  argument of a call opens on the line of the call when it is a function, an object or an array.
- An operator stays at the end of the line it breaks. A chain of two calls or more breaks before its dots.
- Imports at the top of a file go in four groups with a blank line between them: `rt:*`, `crate:*`, packages and relative
  paths, each sorted by its path. The names of an import keep their order. An import without names and a comment with blank
  lines around it stay in their place, and the imports on each side are sorted apart.
- One blank line at most, and none at the start or the end of a block.
- Parentheses are kept as they are written, none added and none removed. Empty statements and empty members are removed.
- A string goes between double quotes, or between single ones when it has more double quotes than single ones, and only
  the quotes that need it are escaped.
- The text of strings, templates and comments never changes, so a long one passes the 100 columns. A template breaks
  nothing that comes before it on its line.
- Lines end in a line feed, and the file ends in one. A byte order mark is kept.

The command parses its own output and writes it only when the program and the comments are the same as in the source.

### `rt lint`

```ts
rt lint [paths…] [--fix] [--format text|json|sarif] [--deny-warnings]
```

Prints what `rt check` finds and what the rules below find on the typed IR, in the diagnostic format. It exits 1
with an error, and with a warning when `--deny-warnings` or `build.deny_warnings` asks for it.

- It reads the modules that the entry points of the project reach, and no module of the standard library nor of a
  dependency. With paths it adds the files they name, checks the whole project and prints only what is in those files.
- `--fix` makes first the rewrites of the diagnostics as `rt fix` does (`contracts/rewrites.md`), and prints what is
  left. `rt fix` makes the rewrites of the rules too, and leaves the rest of their findings to `rt lint`.
- A value without a known type gives no finding, so a program with type errors may have more once they are fixed.
- No comment and no option turns a rule off or changes its severity.

A program of `crates/rt-lint/tests/corpus/` for each rule has the cases of its text.

### `lint::unused-variable`

```ts
severity: error
```

A variable, parameter, function, class or type of a module that nobody reads and that is not exported. A write is
no read: `n += 1` as a statement does not read `n`. A name that starts with `_` is kept, and so are a parameter before one that
is read and a field taken out of an object next to a `...rest`.

### `lint::unused-import`

```ts
severity: error
```

An import with names nobody uses, one finding per declaration. `rt fix` removes the names, or the whole declaration when
none is left; it changes nothing when there is a comment inside. `import "./module"` has no names and is kept.

### `lint::unused-export`

```ts
severity: warning
```

An export of an application module (not a package) never imported. An entry point is read from outside, so its exports
are used, and so is what it gives with `export * from`. `import * as` and `import()` use every export of the module. The
rule says nothing while a module of the project has syntax errors, because its imports are not known.

### `lint::unreachable`

```ts
severity: error
```

Code after `return`, `throw`, `break` or `continue`, also when they are in both branches of an `if`, in a block or in a
`try` and its `catch`. Functions and types may be there. One finding goes from the first statement to the last.

### `lint::floating-promise`

```ts
severity: error
```

A promise neither awaited, returned, stored nor passed to `ctx.waitUntil`. `void` before it is a finding too. One whose
error goes to a function, as in `save().catch(report)` or `save().then(next, report)`, is not. `rt fix` writes `await`
where the function or the module admits it.

### `lint::await-in-loop`

```ts
severity: warning
```

Sequential `await` inside a loop over independent items; suggests `Promise.all`. The loops are `for…of` and a `for` that
counts. A loop with `break`, `return` or `yield`, and one that writes a variable declared outside it, need their order and
give no finding.

### `lint::shadowing`

```ts
severity: warning
```

A binding that shadows another of the same function. A name of an outer function or of the module may be used again.

### `lint::no-console`

```ts
severity: warning
```

`console` in application code outside `src/main.ts`, `scripts/` and the tests; suggests `rt:log`.

### `lint::unsafe-html`

```ts
severity: error
```

`unsafeHTML` with a non-constant argument. A constant is a literal, a template of constants or a `const` that has
one.

### `lint::csrf-off`

```ts
severity: error
```

An action with `csrf: false`, in the call or in the `const` with its options.

### `lint::static-nonce`

```ts
severity: error
```

An AEAD call with a constant nonce, also when the bytes are made of literals.

### `lint::metric-cardinality`

```ts
severity: warning
```

A metric label taken from request data: a value that reads a member of `Ctx`, `Request`, `URL`, `Headers` or
`Cookies`, or a `const` with such a value. The method and the result of a comparison have few values and may be labels.

### `lint::blocking-call`

```ts
severity: error
```

A known blocking native call outside `blocking` code: a function of the C library that waits, such as `sleep`,
`read`, `connect` or `getaddrinfo`, imported from a `c:*` module whose declaration has no `@blocking`.

### `lint::secret-literal`

```ts
severity: error
```

A string literal that looks like a secret, given to a name with the word `key`, `secret`, `token`, `password`, `passwd` or
`passphrase` and without `public` or `publishable`. It looks like one with 16 characters or more, letters and digits,
no spaces and an entropy of 3.5 bits per character. The finding does not print the text.

### `lint::sql-select-star`

```ts
severity: warning
```

`select *` or `select t.*` in a typed query: columns may change; list them. `count(*)` is not one.

### `lint::eq-null`

```ts
severity: warning
```

`== null` where `=== null` or `=== undefined` is meant: the type of the value has only one of the two, and `rt fix` writes
its comparison. With both in the type, `== null` is right.

### `lint::number-for-index`

```ts
severity: warning
```

A `number` parameter named like an index or count (`i`, or a last word `index`, `count` or `len`) in a public function;
suggests `i64` or `i32`. Public functions are those a module exports and the public methods of the classes it exports.

### `lint::object-to-string`

```ts
severity: warning
```

An object whose type declares no `toString`, or a union with one, turned into a text: `value.toString()`,
`String(value)`, `${value}`, `"" + value` and `text += value`. The text is `[object Object]`, or `[object Tag]` with a
`[Symbol.toStringTag]`. The members a class inherits count as its own, and a `[Symbol.toPrimitive]` counts in all of
them but `value.toString()`. A primitive, a function, an array, `unknown`, `object`, `{}` and a type parameter without a
constraint give no finding. A conversion of a value whose type is a class and nothing else is the error
`strict::object-coercion` of the compiler, and the rule does not repeat it. `rt fix` writes `value.toText()` for
`value.toString()` when each object the value may be has a public `toText` that takes no argument and gives a string.

### `lint::money-float`

```ts
severity: error
```

A variable, parameter or field whose last word is of money (`price`, `amount`, `total`, `importe`, `precio`), typed
`number` or without a type and with a first value with decimals; suggests `decimal`.

### `lint::catch-ignore`

```ts
severity: error
```

An empty `catch` block, with or without a comment, or a `.catch(() => {})` on a promise (common rules: errors are never
swallowed).

### `lint::todo-comment`

```ts
severity: error
```

`TODO`, `FIXME` or `XXX` in capitals in a comment (common rules: nothing deferred).

### `lint::test-skip`

```ts
severity: error
```

Any attempt to skip a test: a call of `skip`, `only`, `todo`, `fixme`, `failing`, `skipIf` or `runIf` of what
`rt:test` gives, or of the context of a test.

### `lint::disable-comment`

```ts
severity: error
```

A comment that tries to silence a rule or the checker: one with a line that starts with `eslint-disable`, `@ts-ignore`,
`@ts-nocheck`, `@ts-expect-error`, `biome-ignore`, `prettier-ignore`, `istanbul ignore` or the like of another tool. The
comment changes nothing, and what it hides is fixed at its cause.

### `lint::doc-prose`

```ts
severity: warning
```

A `/**` comment with a word or a phrase of the prose rules, one finding for each one.

### The rules of accessibility

The `lint::a11y-*` rules read the JSX of a module. They know the elements of HTML, and `Image` and `Link` of the standard
library. What depends on something the module does not say gives no finding: an attribute that arrives with a spread, a
value that is not constant, and what another component puts around an element or inside it. The names of attributes are
compared without their case, so `tabIndex` and `tabindex` are the same.

### `lint::a11y-img-alt`

```ts
severity: error
```

`<img>`, `Image` and `<area>` need `alt` (empty for decorative images).

### `lint::a11y-label`

```ts
severity: error
```

Form controls need a `<label>` around them or with their `id`, `aria-label`, `aria-labelledby` or `title`. Hidden inputs and
buttons need none.

### `lint::a11y-accessible-name`

```ts
severity: error
```

Buttons, links and elements with the role of one need text or an accessible name. The `alt` of an image inside is a name,
and what has `aria-hidden` is not.

### `lint::a11y-click-events`

```ts
severity: error
```

`onClick` on a non-interactive element needs a role, `tabIndex` and a key handler. An element with `aria-hidden` or the
role `presentation` needs none.

### `lint::a11y-aria-valid`

```ts
severity: error
```

ARIA attributes and roles must exist and match the element: the attributes, their values, the roles and what each role
needs are those of WAI-ARIA 1.2, and the roles of each element those of ARIA in HTML.

### `lint::a11y-heading-order`

```ts
severity: warning
```

Heading levels do not skip within a component tree. The order starts again after a component of the program, which may
have headings.

### `lint::a11y-tabindex-positive`

```ts
severity: error
```

`tabIndex` greater than 0.

### `lint::a11y-autofocus`

```ts
severity: warning
```

`autoFocus` moves focus without the user asking. In a `<dialog>` it is right.

### `lint::a11y-media-captions`

```ts
severity: warning
```

`<video>` and `<audio>` need a captions track, except with `muted`.

### `lint::a11y-html-lang`

```ts
severity: error
```

The root layout's `<html>` needs `lang`.

### `lint::seo-title-length`

```ts
severity: warning
```

A page title over 60 characters: the `title` of the exported `metadata`, or of an object in `generateMetadata`,
with its `default` and the fixed text of its `template`, and the text inside `Title`. Only the text the module writes
counts, so a title with values of the program is over the limit when its fixed text is.

### `lint::sql-unchecked`

```ts
severity: warning
```

A query with run-time fragments that `rt sql prepare` cannot check: `sql.id` with a name that is not constant,
`sql.join` with a list or a separator that the module does not write whole, and any other fragment whose text the module
does not say, such as a parameter or a choice between two. A `sql.fragment`, a `sql.values` and a `sql.in` always have
the same text, and so does a `const` that holds one. The place is the first of those fragments in the query.

### `lint::unauthorized-action`

```ts
severity: warning
```

A server function (`query`, `action` or `stream`) that reads the session but calls no `authorize`. Reading the
session is `SessionManager.prototype.read`, `ctx.state.session`, `ctx.state.user` and `require` of `auth`. The rule
follows the calls to the functions of the project, in the same module or imported by name, so the session and
`authorize` count where a helper has them. The place is the reading, or the call that leads to it.

### `lint::draft-mode-unprotected`

```ts
severity: error
```

A route that enables draft mode without an authorization check: `draftMode(ctx).enable()` with no check before it in
the functions around it. A check is `authorize`, `can`, the reading of a session or a `verify`,
`signedCookie.unsign`, `hmac.verify`, a `verify` of `sign` and `constantTimeEqual`, there or in a function of the
project that is called before. A function that another one of the project calls is judged where it is called.

### `lint::regex-redos`

```ts
severity: warning
```

A regular expression with nested or overlapping quantifiers that can backtrack exponentially: a literal, a
constant pattern of `RegExp` or `Regex.compile`, and `re`. The patterns count only with a lookaround or a
reference to a group, because the others run on an automaton that reads each character once. `rt-regex` decides it over
the pattern the engine runs: a loop that reads some text in two ways, before a place where the match can still fail. A
pattern of more than 512 characters, with its counted loops written out, is not judged.
