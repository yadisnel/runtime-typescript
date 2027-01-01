# Contract: `rt:validate`

Exports of `rt:validate`.

| Issue code | When |
|---|---|
| `required` | a property that the type asks for is missing |
| `type` | the value is of another kind |
| `enum` | the value is none of the literals of the type |
| `integer` | the number has decimals, or does not fit the integer type |
| `min`, `max` | the number is out of the range |
| `minLength`, `maxLength` | the string or the list is too short or too long |
| `pattern` | the string does not match the regular expression |
| `format` | the string is not of the format |
| `unknownField` | a decoder that refuses unknown fields found one (`unknownFields: "error"`); `validate` never gives it |
| `depth` | the value has more than 64 levels |
| `custom` | the check of a `custom` refinement gave a message |

### `validate`

```ts
function validate<T>(value: unknown): T;
```

Checks a dynamic value (what `JSON.parse` gives, form data, query values) with the validator of `T` and gives a `T`. It
throws a `ValidationError` with the problems, 100 at most. The `T` is a new value when `T` has objects or lists, and it
does not have the fields that `T` does not name. A field of an integer type takes a number without decimals that fits it,
with all its digits when the value holds an `i64` or a `u64`. A field `i64` or `u64` takes a `bigint` of its range too,
which other formats give.

`T` can have `string`, `number`, `boolean`, `null`, the native numbers, literals, enums, arrays, tuples, object types,
unions of them and `unknown`. A type with a function, a class, a symbol, a `bigint`, an index signature or a tuple of any
length does not compile (`validate::type`).

A union that is inside its own members, as the nodes of a tree, needs a property with another literal in each of them.
A value of one without it is tried as each member at each level, and it is wrong once that takes 2,097,152 objects,
elements and units of text in the whole validation. Each of these values that is not inside another gives back 256.

### `tryValidate`

```ts
function tryValidate<T>(value: unknown): Result<T, ValidationError>;
```

The same without a throw: `Ok` with the `T`, or `Err` with the error.

### `is`

```ts
function is<T>(value: unknown): value is T;
```

A type guard with the validator of `T`; it narrows an `unknown`. It stops at the first problem and makes no value
when the answer is `false`. Where the answer is `true` the name it narrows holds the typed value that `validate` gives.

### `validator`

```ts
function validator<T>(): Validator<T>;
```

The validator of `T` as a value, for libraries.

### `Validator`

```ts
interface Validator<T> {
  validate(value: unknown): T;
  tryValidate(value: unknown): Result<T, ValidationError>;
}
```

What `validator` gives.

### `ValidationError`

```ts
class ValidationError extends Error {
  readonly code: "ERR_VALIDATION";
  readonly issues: readonly ValidationIssue[];
}
```

Its message has one line for each issue, with its path and its message.

### `ValidationIssue`

```ts
interface ValidationIssue {
  readonly path: string;
  readonly code: IssueCode;
  readonly message: string;
  readonly params: ValidationParams;
}
```

`path` is a JSON pointer (RFC 6901): `/users/0/email`, and the empty string for the whole value. In the issues of a JSON
text, a key that would make the pointer longer than 1,024 bytes is `…`: `/…/email`.

### `ValidationParams`

```ts
interface ValidationParams {
  readonly expected: string;
  readonly received: string;
}
```

`expected` is what the type asks for: the name of the type, the limit, the pattern, the format, the literals or the name
of the `custom` refinement. `received` is the kind of the value (`null`, `array`, `number`…), and `undefined` for a
property that is missing.

### `IssueCode`

```ts
type IssueCode = "required" | "type" | "enum" | "integer" | "min" | "max" | "minLength" | "maxLength" | "pattern"
  | "format" | "unknownField" | "depth" | "custom";
```

The codes of the table above.

### `Min`

```ts
type Min<N extends number> = { readonly __min?: N };
```

A number not under `N`. Refinements are written as intersections, `age: i32 & Min<0> & Max<150>`. Their only property is
optional, so for the official compiler a plain value fits the refined type.

### `Max`

```ts
type Max<N extends number> = { readonly __max?: N };
```

A number not over `N`.

### `MinLength`

```ts
type MinLength<N extends number> = { readonly __minLength?: N };
```

At least `N` graphemes in a string or `N` elements in an array.

### `MaxLength`

```ts
type MaxLength<N extends number> = { readonly __maxLength?: N };
```

At most `N` graphemes in a string or `N` elements in an array.

### `Pattern`

```ts
type Pattern<R extends string> = { readonly __pattern?: { readonly [pattern in R]: true } };
```

A string with a match of the regular expression `R`, which has the flag `u` and is checked at compile time
(`validate::pattern`). `^` and `$` ask for the whole string. A string with several of them has a match of each one.

### `Email`

```ts
type Email = string & { readonly __format?: "email" };
```

An address that `<input type=email>` accepts in the WHATWG HTML standard.

### `Url`

```ts
type Url = string & { readonly __format?: "url" };
```

An absolute URL that the parser of the WHATWG URL standard takes, with the scheme `http` or `https`. It is written with
`//` and without white space or `\` before its query. The characters of a host that are not ASCII are taken without the
tables of IDNA.

### `Uuid`

```ts
type Uuid = string & { readonly __format?: "uuid" };
```

A UUID of RFC 9562 in its form with hyphens, of any version and in either case.

### `Iso8601`

```ts
type Iso8601 = string & { readonly __format?: "date-time" };
```

A date with its time and its offset as RFC 3339 writes them: `2026-12-23T10:00:00Z`.

### `Trim`

```ts
type Trim = { readonly __trim?: true };
```

The string without the white space at its ends is what the other refinements check and what the `T` has.

### `Integer`

```ts
type Integer = { readonly __integer?: true };
```

A `number` without decimals.

### `Custom`

```ts
type Custom<Name extends string> = { readonly __custom?: { readonly [name in Name]: true } };
```

A value that the check of the refinement `Name` accepts, which `custom` declares. A type may have several of them:
they see a value without other issues, one after another, up to the first that gives a message. Two
limits of the same name, as in `Min<0> & Min<18>`, or two formats are an error of compilation (`validate::type`).

### `custom`

```ts
function custom<T>(name: string, check: (v: T) => string | null): Refinement<T>;
```

Declares the refinement `name` for the types with `Custom<name>`: `check` gives `null` for a value it accepts and the
message of the issue for another. A value is checked once the rest of its type holds. A value that is not of the `T` of
the refinement has an issue with the message `The refinement "x" is for another type`. A type whose refinement nobody has
declared throws an `Error` with the code `ERR_UNKNOWN_REFINEMENT` when it is used.

### `Refinement`

```ts
interface Refinement<T> {
  readonly name: string;
  check(v: T): string | null;
}
```

What `custom` gives.

### `messages`

```ts
function messages(locale: string, table: Partial<Record<IssueCode, string>>): void;
```

Changes the messages of a locale; there are messages for `en` and `es`. In a message, `{expected}` and `{received}` are
the parameters of the issue. A locale without a message for a code uses the one of its language, and then the one of `en`.

### `followLocale`

```ts
function followLocale(active: () => string): void;
```

Says how to know the locale of the messages, asked once for each error. `rt:i18n` calls it; until then the locale
is `en`.

### `jsonSchema`

```ts
function jsonSchema<T>(): unknown;
```

The JSON Schema 2020-12 of `T` as `JSON.parse` gives it, from a text made at compile time, for OpenAPI documents.
The lengths of a string count code points in JSON Schema. `Trim` and `Custom` have no keyword and are left out.
A `Date` and a `Timestamp` are a string with the format `date-time`, a `PlainDate` one with `date`, and the other classes of
`rt:time` a string.
