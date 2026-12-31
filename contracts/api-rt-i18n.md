# Contract: `rt:i18n`

Exports of `rt:i18n`.

### In an island

The browser gets the texts that the code of the island uses, in the language of the page alone. Everything here is there
except `setLocale` and `formatRelative` (`ui::not-in-browser`). A date is a `Date`: the browser has no values of `rt:time`
and no `decimal`. `locale()`, and a call of `Messages.prototype.t` without a locale, have the default of the project, and
`useT` has the locale of the page.

### `defineMessages`

```ts
function defineMessages<M extends MessageTree<M>, L extends string>(base: M, translations: Record<L, DeepPartial<M>>): Messages<M>;
```

Messages are texts in the syntax of ICU MessageFormat 1, in a tree of any depth. A placeholder is one of these:

| Placeholder | Takes | Gives |
| --- | --- | --- |
| `{name}` | Any value | Its text; a number or a `decimal` is written as the locale writes it |
| `{n, number}` | A number or a `decimal` | The number. The styles are `integer`, `percent`, `::percent`, `::currency/EUR`, `::compact-short` and `::compact-long` |
| `{d, date}`, `{d, time}` | `Date`, `Timestamp`, `ZonedDateTime` or `PlainDate` | The date or the time. The styles are `short`, `medium` (without one), `long` and `full` |
| `{n, plural, one {…} other {…}}` | A number | The message of its case: `=5` for one number, or a category of CLDR. `offset:1` after the comma is taken from the number before its category is looked for |
| `{n, selectordinal, …}` | A number | The same with the categories of an order |
| `{x, select, a {…} other {…}}` | A text | The message of its case |

`other` is in every plural and every select. `#` is the number of the nearest plural, less its offset. An apostrophe before
a brace, or before `#` in a plural, quotes the text up to the next one, and two of them are one.

The compiler checks the trees that it can read: object literals, or constants that hold one. A text that is no message is
`i18n::syntax` (error). A text that a translation lacks is `i18n::missing-key` (warning), and the one of the base locale
takes its place. A placeholder that the text of the base locale does not have is `i18n::placeholder` (error). A text that
the compiler does not know is read the first time it is used, and `ERR_I18N_SYNTAX` is thrown when it is no message.

### `Messages.prototype.t`

```ts
t<K extends KeyOf<M>>(key: K, vars?: VarsOf<M, K>, locale?: string): string;
```

The key is the path of the text, as `"cart.items"`: another one is an error of types. The variables are checked against the
placeholders of the text in every locale (`i18n::placeholder`). With a key or messages that are known only when the program
runs, a variable that is missing or is of another type throws `ERR_I18N_PLACEHOLDER`.

The text is that of the translation nearest to `locale` by lookup (`es` for `es-MX`), or else that of the base locale. Its
numbers and dates are written as in `locale`, which is `locale()` when the call gives none. The case of a plural is that of
the language of the text, which for the base locale is `[i18n] default`.

### `Messages.prototype.has`

```ts
has(key: string, locale: string): boolean;
```

Whether the translation nearest to `locale` has a text of its own for the key. With no translation near, it is whether the
base locale has it.

### `useT`

```ts
function useT<M>(messages: Messages<M>): (key: KeyOf<M>, vars?: object) => string;
```

The texts in the locale of the page of a component: that of its request, as `locale(ctx)` gives it, or the one of the
project for a page that no route has. In an island it is the locale of the page.

A component calls it before its first `await`, or else it throws `ERR_UI_CONTEXT`. The function that it gives keeps its locale
after that. Its calls are checked as those of `Messages.prototype.t`.

### `locale`

```ts
function locale(ctx?: Ctx): string;
```

The request locale: from the first segment of the path (`/es/…`) when `[i18n] routing = "prefix"` and it is one of the
locales of the project, else the `locale` cookie, else `Accept-Language` matched against `[i18n] locales`, else the default. It
is always one of the locales of the project: what a tag asks for beside its language, as in `es-u-nu-arab`, is left out.

The path of the request is not changed: the routes of `/es/cart` and `/fr/cart` are those of a folder `[locale]`.

Without a context it is the default of the project, which is also the locale of the messages of `rt:validate` in a program
that imports `rt:i18n`.

### `setLocale`

```ts
function setLocale(ctx: Ctx, locale: string): void;
```

Puts the locale in the cookie `locale` for a year, with `Path=/` and `SameSite=Lax`. A locale that the project does not have
throws a `RangeError`.

### `negotiate`

```ts
function negotiate(acceptLanguage: string, available: readonly string[], fallback: string): string;
```

The first of `available` that RFC 4647 lookup finds for the ranges of the header, the ones with the greatest weight first, or
`fallback`. A range with the weight 0, or with one that is not a weight, is left out, and `*` finds nothing. Only the
first 64 ranges of a header are read, here and in `locale`.

### `formatNumber`

```ts
function formatNumber(n: number | decimal | i64, options?: Intl.NumberFormatOptions & { locale?: string }): string;
```

The options are those of `Intl.NumberFormat`. A `decimal` and an `i64` keep all their digits.

### `formatDate`

```ts
function formatDate(d: Date | Timestamp | ZonedDateTime | PlainDate, options?: Intl.DateTimeFormatOptions & { locale?: string }): string;
```

The options are those of `Intl.DateTimeFormat`. A `ZonedDateTime` is written in its zone unless the options have another,
and a `PlainDate` has the same day in every zone.

### `formatRelative`

```ts
function formatRelative(d: Duration | Timestamp, options?: { locale?: string; numeric?: "always" | "auto" }): string;
```

A `Duration` is counted from now, and one below zero is in the past; a `Timestamp` is compared with `clock.now()`. The unit
is the greatest one that fits once among the year of 365 days, the month of 30, the day, the hour, the minute and the
second, and the rest is dropped: 90 minutes are `in 1 hour`.

### `formatList`

```ts
function formatList(items: readonly string[], options?: { locale?: string; type?: "conjunction" | "disjunction" | "unit" }): string;
```

The list as `Intl.ListFormat` writes it, a `conjunction` when the call does not say.

### `plural`

```ts
function plural(n: number | i64, locale?: string): "zero" | "one" | "two" | "few" | "many" | "other";
```

CLDR plural rules.

### `displayName`

```ts
function displayName(code: string, type: "region" | "language" | "currency" | "script", locale?: string): string;
```

The name of a country, a language, a currency or a script in the language of `locale`, or the code when CLDR has no name for
it.

### `compare`

```ts
function compare(a: string, b: string, locale?: string): i32;
```

The order of two texts with the collation of CLDR: -1, 0 or 1.
