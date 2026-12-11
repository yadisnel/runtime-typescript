# Contract: `RegExp`

ECMAScript regular expressions; Annex B features are not supported.

### `RegExp`

```ts
constructor(pattern: string | RegExp, flags?: string);
```

ECMAScript syntax and semantics through `regress`; literal patterns are validated at compile time and compiled once per core on first use; dynamic patterns throw `SyntaxError` on invalid syntax.

### `RegExp.escape`

```ts
static escape(s: string): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `RegExp.prototype.exec`

```ts
exec(s: string): RegExpExecArray | null;
```

Group names of a literal pattern are typed.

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
