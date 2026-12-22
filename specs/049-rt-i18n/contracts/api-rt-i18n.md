# Contract: `rt:i18n`

Exports of `rt:i18n`.

### `defineMessages`

```ts
function defineMessages<M extends MessageTree<M>, L extends string>(base: M, translations: Record<L, DeepPartial<M> | (() => Promise<DeepPartial<M>>)>): Messages<M>;
```

Messages in ICU MessageFormat 1 syntax (plurals, select, numbers, dates); every key and every placeholder is checked at compile time against the base locale: a missing translation is `i18n::missing-key` (warning, falls back to the base) and a placeholder mismatch is `i18n::placeholder` (error).

### `Messages.prototype.t`

```ts
t<K extends KeyOf<M>>(key: K, vars?: VarsOf<M, K>, locale?: string): string;
```

The key is a typed path (`"cart.items"`); variables are typed by the message's placeholders.

### `Messages.prototype.has`

```ts
has(key: string, locale: string): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `useT`

```ts
function useT<M>(messages: Messages<M>): (key: KeyOf<M>, vars?: object) => string;
```

In components: uses the request locale on the server and the page locale in islands (only the keys an island uses are sent to it).

### `locale`

```ts
function locale(ctx?: Ctx): string;
```

The request locale: from the route prefix (`/es/…`) when `[i18n] routing = "prefix"`, else the `locale` cookie, else `Accept-Language` matched against `[i18n] locales`, else the default.

### `setLocale`

```ts
function setLocale(ctx: Ctx, locale: string): void;
```

Sets the cookie.

### `negotiate`

```ts
function negotiate(acceptLanguage: string, available: readonly string[], fallback: string): string;
```

RFC 4647 lookup.

### `formatNumber`

```ts
function formatNumber(n: number | decimal | i64, options?: Intl.NumberFormatOptions & { locale?: string }): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `formatDate`

```ts
function formatDate(d: Date | Timestamp | ZonedDateTime | PlainDate, options?: Intl.DateTimeFormatOptions & { locale?: string }): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `formatRelative`

```ts
function formatRelative(d: Duration | Timestamp, options?: { locale?: string; numeric?: "always" | "auto" }): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `formatList`

```ts
function formatList(items: readonly string[], options?: { locale?: string; type?: "conjunction" | "disjunction" | "unit" }): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `plural`

```ts
function plural(n: number | i64, locale?: string): "zero" | "one" | "two" | "few" | "many" | "other";
```

CLDR plural rules.

### `displayName`

```ts
function displayName(code: string, type: "region" | "language" | "currency" | "script", locale?: string): string;
```

Country names in the language (the interface rule of `CLAUDE.md`).

### `compare`

```ts
function compare(a: string, b: string, locale?: string): i32;
```

ICU collation.
