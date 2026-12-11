# Contract: `rt:validate`

Exports of `rt:validate`. Issue codes: `required`, `type`, `min`, `max`, `minLength`, `maxLength`, `pattern`, `format`, `enum`, `integer`, `unknownField`, `custom`.

### `validate`

```ts
function validate<T>(value: unknown): T;
```

Checks a dynamic value (a `JsonValue`, form data, query values) against `T` with a validator generated from the type; throws `ValidationError` with every problem.

### `tryValidate`

```ts
function tryValidate<T>(value: unknown): Result<T, ValidationError>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `is`

```ts
function is<T>(value: unknown): value is T;
```

A type guard generated from `T`; usable to narrow `unknown` (003).

### `validator`

```ts
function validator<T>(): Validator<T>;
```

The generated validator as a value, for libraries.

### `ValidationError`

```ts
class ValidationError extends Error { code: "ERR_VALIDATION"; issues: ValidationIssue[] }
```

`issues` lists `{ path, code, message, params }` with JSON-pointer paths; `message` is localized by `rt:i18n` when a locale is active (049).

### `Min`

```ts
type Min<N extends number> = { readonly __min: N };
```

Refinements as intersection brands on fields: `age: i32 & Min<0> & Max<150>`; erased for the official compiler (they are optional brand properties) and enforced by the generated validator.

### `Max`

```ts
type Max<N extends number> = { readonly __max: N };
```

Behaviour as described; errors carry the stable codes of this specification.

### `MinLength`

```ts
type MinLength<N extends number> = { readonly __minLength: N };
```

Characters (graphemes) for strings, elements for arrays.

### `MaxLength`

```ts
type MaxLength<N extends number> = { readonly __maxLength: N };
```

Behaviour as described; errors carry the stable codes of this specification.

### `Pattern`

```ts
type Pattern<R extends string> = { readonly __pattern: R };
```

A regular expression literal checked at compile time.

### `Email`

```ts
type Email = string & { readonly __format: "email" };
```

WHATWG `input type=email` grammar.

### `Url`

```ts
type Url = string & { readonly __format: "url" };
```

WHATWG URL with `http` or `https`.

### `Uuid`

```ts
type Uuid = string & { readonly __format: "uuid" };
```

Behaviour as described; errors carry the stable codes of this specification.

### `Iso8601`

```ts
type Iso8601 = string & { readonly __format: "date-time" };
```

Behaviour as described; errors carry the stable codes of this specification.

### `Trim`

```ts
type Trim = { readonly __trim: true };
```

Trims before checking and stores the trimmed value.

### `Integer`

```ts
type Integer = { readonly __integer: true };
```

For `number` fields.

### `custom`

```ts
function custom<T>(name: string, check: (v: T) => string | null): Refinement<T>;
```

A named refinement with its own message code.

### `messages`

```ts
function messages(locale: string, table: Partial<Record<IssueCode, string>>): void;
```

Overrides messages per locale; defaults exist for `en` and `es`.

### `jsonSchema`

```ts
function jsonSchema<T>(): JsonValue;
```

JSON Schema 2020-12 of `T`, generated at compile time, for OpenAPI documents (062).
