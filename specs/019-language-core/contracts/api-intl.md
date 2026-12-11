# Contract: `Intl`

ECMA-402 with rt's CLDR data (D-050) and the locales of D-034.

### `Intl.getCanonicalLocales`

```ts
getCanonicalLocales(locales?: string | string[]): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.supportedValuesOf`

```ts
supportedValuesOf(key: "calendar" | "collation" | "currency" | "numberingSystem" | "timeZone" | "unit"): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.NumberFormat`

```ts
constructor(locales?: string | string[], options?: Intl.NumberFormatOptions);
```

Locales limited to those embedded by `[i18n] locales` (D-034); an unknown locale falls back by ECMA-402 lookup to an embedded one.

### `Intl.NumberFormat.supportedLocalesOf`

```ts
static supportedLocalesOf(locales: string | string[]): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.NumberFormat.prototype.format`

```ts
format(...args: IntlNumberFormatArgs<"format">): IntlNumberFormatResult<"format">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.NumberFormat.prototype.formatToParts`

```ts
formatToParts(...args: IntlNumberFormatArgs<"formatToParts">): IntlNumberFormatResult<"formatToParts">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.NumberFormat.prototype.formatRange`

```ts
formatRange(...args: IntlNumberFormatArgs<"formatRange">): IntlNumberFormatResult<"formatRange">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.NumberFormat.prototype.formatRangeToParts`

```ts
formatRangeToParts(...args: IntlNumberFormatArgs<"formatRangeToParts">): IntlNumberFormatResult<"formatRangeToParts">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.NumberFormat.prototype.resolvedOptions`

```ts
resolvedOptions(...args: IntlNumberFormatArgs<"resolvedOptions">): IntlNumberFormatResult<"resolvedOptions">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.DateTimeFormat`

```ts
constructor(locales?: string | string[], options?: Intl.DateTimeFormatOptions);
```

Locales limited to those embedded by `[i18n] locales` (D-034); an unknown locale falls back by ECMA-402 lookup to an embedded one.

### `Intl.DateTimeFormat.supportedLocalesOf`

```ts
static supportedLocalesOf(locales: string | string[]): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.DateTimeFormat.prototype.format`

```ts
format(...args: IntlDateTimeFormatArgs<"format">): IntlDateTimeFormatResult<"format">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.DateTimeFormat.prototype.formatToParts`

```ts
formatToParts(...args: IntlDateTimeFormatArgs<"formatToParts">): IntlDateTimeFormatResult<"formatToParts">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.DateTimeFormat.prototype.formatRange`

```ts
formatRange(...args: IntlDateTimeFormatArgs<"formatRange">): IntlDateTimeFormatResult<"formatRange">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.DateTimeFormat.prototype.formatRangeToParts`

```ts
formatRangeToParts(...args: IntlDateTimeFormatArgs<"formatRangeToParts">): IntlDateTimeFormatResult<"formatRangeToParts">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.DateTimeFormat.prototype.resolvedOptions`

```ts
resolvedOptions(...args: IntlDateTimeFormatArgs<"resolvedOptions">): IntlDateTimeFormatResult<"resolvedOptions">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.PluralRules`

```ts
constructor(locales?: string | string[], options?: Intl.PluralRulesOptions);
```

Locales limited to those embedded by `[i18n] locales` (D-034); an unknown locale falls back by ECMA-402 lookup to an embedded one.

### `Intl.PluralRules.supportedLocalesOf`

```ts
static supportedLocalesOf(locales: string | string[]): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.PluralRules.prototype.select`

```ts
select(...args: IntlPluralRulesArgs<"select">): IntlPluralRulesResult<"select">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.PluralRules.prototype.selectRange`

```ts
selectRange(...args: IntlPluralRulesArgs<"selectRange">): IntlPluralRulesResult<"selectRange">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.PluralRules.prototype.resolvedOptions`

```ts
resolvedOptions(...args: IntlPluralRulesArgs<"resolvedOptions">): IntlPluralRulesResult<"resolvedOptions">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.Collator`

```ts
constructor(locales?: string | string[], options?: Intl.CollatorOptions);
```

Locales limited to those embedded by `[i18n] locales` (D-034); an unknown locale falls back by ECMA-402 lookup to an embedded one.

### `Intl.Collator.supportedLocalesOf`

```ts
static supportedLocalesOf(locales: string | string[]): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.Collator.prototype.compare`

```ts
compare(...args: IntlCollatorArgs<"compare">): IntlCollatorResult<"compare">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.Collator.prototype.resolvedOptions`

```ts
resolvedOptions(...args: IntlCollatorArgs<"resolvedOptions">): IntlCollatorResult<"resolvedOptions">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.RelativeTimeFormat`

```ts
constructor(locales?: string | string[], options?: Intl.RelativeTimeFormatOptions);
```

Locales limited to those embedded by `[i18n] locales` (D-034); an unknown locale falls back by ECMA-402 lookup to an embedded one.

### `Intl.RelativeTimeFormat.supportedLocalesOf`

```ts
static supportedLocalesOf(locales: string | string[]): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.RelativeTimeFormat.prototype.format`

```ts
format(...args: IntlRelativeTimeFormatArgs<"format">): IntlRelativeTimeFormatResult<"format">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.RelativeTimeFormat.prototype.formatToParts`

```ts
formatToParts(...args: IntlRelativeTimeFormatArgs<"formatToParts">): IntlRelativeTimeFormatResult<"formatToParts">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.RelativeTimeFormat.prototype.resolvedOptions`

```ts
resolvedOptions(...args: IntlRelativeTimeFormatArgs<"resolvedOptions">): IntlRelativeTimeFormatResult<"resolvedOptions">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.ListFormat`

```ts
constructor(locales?: string | string[], options?: Intl.ListFormatOptions);
```

Locales limited to those embedded by `[i18n] locales` (D-034); an unknown locale falls back by ECMA-402 lookup to an embedded one.

### `Intl.ListFormat.supportedLocalesOf`

```ts
static supportedLocalesOf(locales: string | string[]): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.ListFormat.prototype.format`

```ts
format(...args: IntlListFormatArgs<"format">): IntlListFormatResult<"format">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.ListFormat.prototype.formatToParts`

```ts
formatToParts(...args: IntlListFormatArgs<"formatToParts">): IntlListFormatResult<"formatToParts">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.ListFormat.prototype.resolvedOptions`

```ts
resolvedOptions(...args: IntlListFormatArgs<"resolvedOptions">): IntlListFormatResult<"resolvedOptions">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.DisplayNames`

```ts
constructor(locales?: string | string[], options?: Intl.DisplayNamesOptions);
```

Locales limited to those embedded by `[i18n] locales` (D-034); an unknown locale falls back by ECMA-402 lookup to an embedded one.

### `Intl.DisplayNames.supportedLocalesOf`

```ts
static supportedLocalesOf(locales: string | string[]): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.DisplayNames.prototype.of`

```ts
of(...args: IntlDisplayNamesArgs<"of">): IntlDisplayNamesResult<"of">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.DisplayNames.prototype.resolvedOptions`

```ts
resolvedOptions(...args: IntlDisplayNamesArgs<"resolvedOptions">): IntlDisplayNamesResult<"resolvedOptions">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.Segmenter`

```ts
constructor(locales?: string | string[], options?: Intl.SegmenterOptions);
```

Locales limited to those embedded by `[i18n] locales` (D-034); an unknown locale falls back by ECMA-402 lookup to an embedded one.

### `Intl.Segmenter.supportedLocalesOf`

```ts
static supportedLocalesOf(locales: string | string[]): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Intl.Segmenter.prototype.segment`

```ts
segment(...args: IntlSegmenterArgs<"segment">): IntlSegmenterResult<"segment">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.

### `Intl.Segmenter.prototype.resolvedOptions`

```ts
resolvedOptions(...args: IntlSegmenterArgs<"resolvedOptions">): IntlSegmenterResult<"resolvedOptions">;
```

ECMA-402 semantics with rt's CLDR data; argument and result types as in the TypeScript `lib.es2024.intl.d.ts` declarations.
