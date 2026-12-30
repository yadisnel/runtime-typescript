# Contract: `String`

Strings follow 004: UTF-16 indexes over WTF-8 storage.

### `String`

```ts
function String(value: unknown): string;
```

Conversion; objects need a `toString` method (003).

### `String.fromCharCode`

```ts
static fromCharCode(...codes: i32[]): string;
```

Lone surrogates are kept (D-018).

### `String.fromCodePoint`

```ts
static fromCodePoint(...points: i32[]): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.raw`

```ts
static raw(template: TemplateStringsArray, ...subs: unknown[]): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.length`

```ts
readonly length: i64;
```

UTF-16 code units, O(1) (004).

### `String.prototype.at`

```ts
at(index: i64): string | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.charAt`

```ts
charAt(index: i64): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.charCodeAt`

```ts
charCodeAt(index: i64): f64;
```

`NaN` out of range.

### `String.prototype.codePointAt`

```ts
codePointAt(index: i64): i32 | undefined;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.concat`

```ts
concat(...strings: string[]): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.endsWith`

```ts
endsWith(search: string, end?: i64): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.includes`

```ts
includes(search: string, from?: i64): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.indexOf`

```ts
indexOf(search: string, from?: i64): i64;
```

Two-way search on the bytes, result in UTF-16 units.

### `String.prototype.isWellFormed`

```ts
isWellFormed(): boolean;
```

False when the string has lone surrogates (flag of 004).

### `String.prototype.lastIndexOf`

```ts
lastIndexOf(search: string, from?: i64): i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.localeCompare`

```ts
localeCompare(other: string, locales?: string | string[], options?: Intl.CollatorOptions): i32;
```

UCA collation of `rt-collation` with the tailorings of the embedded locales; without locales, the root collation.

### `String.prototype.match`

```ts
match(re: RegExp | string): RegExpMatchArray | null;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.matchAll`

```ts
matchAll(re: RegExp): RegExpStringIterator<RegExpExecArray>;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.normalize`

```ts
normalize(form?: "NFC" | "NFD" | "NFKC" | "NFKD"): string;
```

Normalization with the Unicode data of `rt-cldr`.

### `String.prototype.padEnd`

```ts
padEnd(length: i64, fill?: string): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.padStart`

```ts
padStart(length: i64, fill?: string): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.repeat`

```ts
repeat(count: i64): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.replace`

```ts
replace(pattern: string | RegExp, replacement: string | ((match: string, ...rest: unknown[]) => string)): string;
```

The replacer's rest parameters are typed by the pattern's groups when the pattern is a literal.

### `String.prototype.replaceAll`

```ts
replaceAll(pattern: string | RegExp, replacement: string | ((match: string, ...rest: unknown[]) => string)): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.search`

```ts
search(re: RegExp | string): i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.slice`

```ts
slice(start?: i64, end?: i64): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.split`

```ts
split(separator: string | RegExp, limit?: i64): string[];
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.startsWith`

```ts
startsWith(search: string, position?: i64): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.substring`

```ts
substring(start: i64, end?: i64): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.toLocaleLowerCase`

```ts
toLocaleLowerCase(locales?: string | string[]): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.toLocaleUpperCase`

```ts
toLocaleUpperCase(locales?: string | string[]): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.toLowerCase`

```ts
toLowerCase(): string;
```

ASCII fast path; full Unicode mapping otherwise.

### `String.prototype.toString`

```ts
toString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.toUpperCase`

```ts
toUpperCase(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.toWellFormed`

```ts
toWellFormed(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.trim`

```ts
trim(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.trimEnd`

```ts
trimEnd(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.trimStart`

```ts
trimStart(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `String.prototype.valueOf`

```ts
valueOf(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
