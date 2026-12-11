# Contract: `rt:ui`

Exports of `rt:ui` for server and shared code. Island functions are in 043.

### `signal`

```ts
function signal<T>(initial: T, options?: { equals?: (a: T, b: T) => boolean }): [get: () => T, set: (v: T | ((prev: T) => T)) => void];
```

Fine-grained reactive value with Solid-like semantics; on the server a signal is a plain value read once per render.

### `computed`

```ts
function computed<T>(f: () => T): () => T;
```

Derived value, recomputed lazily when a dependency changes (client).

### `effect`

```ts
function effect(f: () => void | (() => void)): void;
```

Runs after render on the client when its dependencies change; never on the server.

### `batch`

```ts
function batch<T>(f: () => T): T;
```

Groups updates.

### `untrack`

```ts
function untrack<T>(f: () => T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `onMount`

```ts
function onMount(f: () => void | (() => void)): void;
```

Client only.

### `onCleanup`

```ts
function onCleanup(f: () => void): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `store`

```ts
function store<T extends object>(initial: T): [T, SetStoreFunction<T>];
```

Nested reactive object with path setters.

### `resource`

```ts
function resource<T, S>(source: () => S, fetcher: (s: S) => Promise<T>): Resource<T>;
```

Async data that suspends the nearest `Suspense` while loading.

### `createContext`

```ts
function createContext<T>(defaultValue: T): Context<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `useContext`

```ts
function useContext<T>(ctx: Context<T>): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Suspense`

```ts
function Suspense(props: { fallback: JSX.Element; children: JSX.Element }): JSX.Element;
```

Server: emits the fallback with a marker and streams the content when its data resolves (section 8.3); client: shows the fallback while resources load.

### `ErrorBoundary`

```ts
function ErrorBoundary(props: { fallback: (e: Error, reset: () => void) => JSX.Element; children: JSX.Element }): JSX.Element;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Show`

```ts
function Show<T>(props: { when: T | undefined | null | false; fallback?: JSX.Element; children: JSX.Element | ((v: NonNullable<T>) => JSX.Element) }): JSX.Element;
```

Behaviour as described; errors carry the stable codes of this specification.

### `For`

```ts
function For<T>(props: { each: readonly T[]; fallback?: JSX.Element; key?: (v: T) => string | i64; children: (v: T, i: () => i64) => JSX.Element }): JSX.Element;
```

Keyed list rendering.

### `Switch`

```ts
function Switch(props: { fallback?: JSX.Element; children: JSX.Element }): JSX.Element;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Match`

```ts
function Match<T>(props: { when: T; children: JSX.Element }): JSX.Element;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Dynamic`

```ts
function Dynamic<P>(props: { component: Component<P> } & P): JSX.Element;
```

The component is one of a known union, resolved statically per member.

### `Portal`

```ts
function Portal(props: { mount?: string; children: JSX.Element }): JSX.Element;
```

Client only; the server renders nothing for it.

### `Head`

```ts
function Head(props: { children: JSX.Element }): JSX.Element;
```

Collects `title`, `meta`, `link` and `script` elements into the document head during streaming (the head is sent before the body when they are known before the first `Suspense`).

### `Title`

```ts
function Title(props: { children: string }): JSX.Element;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Meta`

```ts
function Meta(props: JSX.MetaHTMLAttributes): JSX.Element;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Form`

```ts
function Form<I>(props: { action: Action<I, unknown>; children: JSX.Element } & JSX.FormHTMLAttributes): JSX.Element;
```

A form bound to a server action (044) that works without JavaScript and becomes a `fetch` call when an island includes it.

### `unsafeHTML`

```ts
function unsafeHTML(html: string): JSX.Element;
```

The only way to insert HTML without escaping (principle VI); flagged by `rt lint` (`lint::unsafe-html`) unless the argument is a literal or a `comptime` value.

### `Layout`

```ts
type Layout = Component<{ children: JSX.Element; ctx: Ctx }>;
```

The default export of `_layout.tsx` files.

### `Page`

```ts
type Page<D> = Component<{ data: D; ctx: Ctx }>;
```

The default export of a `.tsx` route; `D` is the awaited return type of its `loader`.

### `loader`

```ts
type Loader<P extends object, D> = (ctx: Ctx<P>) => D | Promise<D>;
```

Exported by a `.tsx` route as `loader`; runs on the server before rendering; may throw `HttpError` or return `ctx.redirect`.

### `render`

```ts
function render(element: JSX.Element, options?: { status?: i32; headers?: HeadersInit; stream?: boolean }): Response;
```

Renders a component tree to a streaming HTML response outside route files.

### `renderToString`

```ts
function renderToString(element: JSX.Element): Promise<string>;
```

Waits for every `Suspense`; for emails (050) and tests.

### `JSX.IntrinsicElements`

```ts
namespace JSX { interface IntrinsicElements { /* every HTML and SVG element with typed attributes */ } }
```

Attributes typed per element; `class` (also `className`), `style` as a string or a typed object, `on*` handlers only inside islands (`ui::handler-outside-island`).
