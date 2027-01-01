# Contract: `rt-env.d.ts`

The global declarations of an rt project. `rt new` writes the file; `rt check` regenerates it when the
toolchain version changes. For the official compiler the numeric types are aliases of `number`; for rt they are native.
These entries only declare the names: `rt:num` and `rt:http` have what they do.

### `i32`

```ts
type i32 = number;
```

Signed 32-bit integer.

### `i64`

```ts
type i64 = number;
```

Signed 64-bit integer; values beyond ±2^53 are exact in rt only (JD-001).

### `u8`

```ts
type u8 = number;
```

Unsigned 8-bit integer.

### `u32`

```ts
type u32 = number;
```

Unsigned 32-bit integer.

### `u64`

```ts
type u64 = number;
```

Unsigned 64-bit integer.

### `f32`

```ts
type f32 = number;
```

32-bit float.

### `f64`

```ts
type f64 = number;
```

64-bit float, the same as `number`, named for symmetry in signatures.

### `Ctx`

```ts
interface Ctx<P extends object = object> { /* declared by rt:http */ }
```

The request context, generic in the route parameters.

### `comptime`

```ts
declare function comptime<T>(f: () => T): T;
```

Evaluates `f` during the build.

### `RtEnv`

```ts
interface RtEnv { readonly mode: "development" | "release" | "test"; readonly target: "linux-x64" | "linux-arm64"; }
declare const rt: RtEnv;
```

Compile-time constants of the build.

### `Error`

```ts
interface Error { code?: any; }
```

The `code` that the errors of rt have, which the library of the official compiler lacks. In rt it is a `string`. For the
official compiler it is `any`, because the `code` of its `DOMException` is a number.

### `ErrorConstructor`

```ts
interface ErrorConstructor { stackTraceLimit: number; }
```

The most frames that a stack has. `Error.stackTraceLimit` of `api-errors.md` says what it does.

### `ImportMeta`

```ts
interface ImportMeta { url: string; readonly filename: string; readonly dirname: string; }
```

Constants of the build with the place of the module: for `src/main.ts`, `filename` is `src/main.ts`, `dirname` is `src`
and `url` is `file:///src/main.ts`. They are the same on every machine (JD-102). `url` has the modifiers that the
declarations of the DOM give it.
