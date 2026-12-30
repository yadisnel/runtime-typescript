# Contract: `RegExp`

ECMAScript regular expressions; Annex B features are not supported.

### `RegExp`

```ts
constructor(pattern: string | RegExp, flags?: string);
```

ECMAScript syntax and semantics through `regress` (`rt-regex`). A literal pattern is validated at compile time, and each core compiles it once, on its first use. A pattern that is only known when the program runs throws `SyntaxError` when it is wrong. `RegExp(pattern, flags)` without `new` is the same, and gives the object it gets when that is a `RegExp` and there are no flags.

### `RegExp.escape`

```ts
static escape(s: string): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.exec`

```ts
exec(s: string): RegExpExecArray | null;
```

The match is an array with `index`, `input`, `groups` and, with the flag `d`, `indices` (010 `layouts.md`). A group that took no part is `undefined`; where the program asks for a `string` in its place, a `TypeError` is thrown (JD-057).

### `RegExp.prototype.test`

```ts
test(s: string): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.flags`

```ts
readonly flags: string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.source`

```ts
readonly source: string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.global`

```ts
readonly global: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.ignoreCase`

```ts
readonly ignoreCase: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.multiline`

```ts
readonly multiline: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.sticky`

```ts
readonly sticky: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.unicode`

```ts
readonly unicode: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.unicodeSets`

```ts
readonly unicodeSets: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.dotAll`

```ts
readonly dotAll: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.hasIndices`

```ts
readonly hasIndices: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.lastIndex`

```ts
lastIndex: i64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.toString`

```ts
toString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
