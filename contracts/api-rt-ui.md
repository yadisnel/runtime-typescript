# Contract: `rt:ui`

Exports of `rt:ui` for server and shared code. [Islands](api-islands.md) have theirs.

### `JSX.Element`

```ts
namespace JSX {
  type Element = Html | string | number | bigint | boolean | null | undefined | readonly Element[];
  type Child = Element | Promise<Element> | readonly Child[];
}
```

`Element` is what JSX makes. A component gives a `Child`, which also goes inside a tag. `Html` is the class of the elements that JSX and `unsafeHTML` make; a
program cannot make one in another way. A text is escaped, a number is written as `String` writes it, and `true`,
`false`, `null` and `undefined` write nothing. A list writes its elements in order. A promise is what an `async`
component gives: it is written when it is settled, in its place. A prop of type `Element`, such as `children`, takes a
promise that is written inside the tag, because the compiler makes an element of it. An attribute, such as `fallback`,
takes the element of a component: `fallback={<Late />}`.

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

Runs `f` and gives its result. The signals that `f` reads do not become dependencies of the computation around it. On the
server it only calls `f`.

### `onMount`

```ts
function onMount(f: () => void | (() => void)): void;
```

Client only.

### `onCleanup`

```ts
function onCleanup(f: () => void): void;
```

Runs `f` in the browser when the component leaves the page or before the effect around it runs again. The server never
calls `f`.

### `store`

```ts
type SetStoreFunction<T extends object> = (change: (state: T) => void) => void;
function store<T extends object>(initial: T): [state: T, set: SetStoreFunction<T>];
```

An object whose properties, also those of the objects inside, are read and written one by one. The function given to `set`
writes them: `set((state) => { state.user.name = "Ana"; })`.

### `resource`

```ts
interface ResourceState {
  loading: () => boolean;
  error: () => Error | undefined;
  refetch: () => Promise<void>;
}
type Resource<T> = [get: () => T, state: ResourceState];
function resource<T, S>(source: () => S, fetcher: (s: S) => Promise<T>): Resource<T>;
```

Async data that suspends the nearest `Suspense` while loading. `get` gives the value, and throws the error of the request
when it failed. `refetch` does nothing on the server but wait for the request.

A component may call `get` in its body or in its elements. When it calls it in its body and there is no value yet, the
component is called again once there is one: its resources are the same, and the rest of its body runs as the first time, so
its signals have their first values. In the browser, what the server wrote stays in the page until the value comes. Once
the island is ready, a value that is on its way shows the `fallback` of the nearest `Suspense`, or nothing without one.

### `createContext`

```ts
function createContext<T>(defaultValue: T): Context<T>;
```

A context has a `Provider`, a component with the props `value` and `children`. What is inside it reads `value`.

### `useContext`

```ts
function useContext<T>(ctx: Context<T>): T;
```

The value of the nearest `Provider` of `ctx` around the component, or the default value of the context when there is none.
A component calls it before its first `await`; later, it throws `ERR_UI_CONTEXT`.

### `Suspense`

```ts
function Suspense(props: { fallback: JSX.Element; children: JSX.Element }): JSX.Element;
```

Server: emits the fallback with a marker and streams the content when its data resolves; client: shows the fallback while resources load.

### `ErrorBoundary`

```ts
function ErrorBoundary(props: { fallback: (e: Error, reset: () => void) => JSX.Element; children: JSX.Element }): JSX.Element;
```

Renders `children`. When a component inside throws, what it had rendered is left out and `fallback` is rendered with the
error. `reset` does nothing on the server.

### `Show`

```ts
function Show<T>(props: { when: T | undefined | null | false; fallback?: JSX.Element; children: JSX.Element | ((v: NonNullable<T>) => JSX.Element) }): JSX.Element;
```

Renders `children` when `when` is truthy, and `fallback` otherwise. A function as `children` takes the value.

### `For`

```ts
function For<T>(props: { each: readonly T[]; fallback?: JSX.Element; key?: (v: T) => string | i64; children: (v: T, i: () => i64) => JSX.Element }): JSX.Element;
```

Keyed list rendering.

### `Switch`

```ts
function Switch(props: { fallback?: JSX.Element; children: JSX.Element }): JSX.Element;
```

Renders the first `Match` among its children whose `when` is truthy, or `fallback` when there is none.

### `Match`

```ts
function Match<T>(props: { when: T; children: JSX.Element }): JSX.Element;
```

A case of a `Switch`. Outside one, it renders its children when `when` is truthy.

### `Dynamic`

```ts
function Dynamic<P, E extends JSX.Child>(props: { component: (props: P) => E } & P): E;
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

Collects `title`, `meta`, `link` and `script` elements into the document head during streaming (the head is sent before the body when they are known before the first `Suspense`). What waits goes in the head with the
block that it is in. The head has nothing of a part whose place an `ErrorBoundary` or an error page takes, unless it had gone before the error.

### `Title`

```ts
function Title(props: { children: string }): JSX.Element;
```

The title of the document. When several components give one, the last one rendered wins.

### `Meta`

```ts
function Meta(props: JSX.MetaHTMLAttributes): JSX.Element;
```

A `meta` element of the head. A later one with the same `name`, `property` or `charset`, and the same `media`, replaces the earlier one.

### `Form`

```ts
function Form(props: { action: AnyAction } & Omit<JSX.FormHTMLAttributes, "action" | "method">): JSX.Element;
```

A form bound to a server action that works without JavaScript and becomes a `fetch` call when an island includes it.
The action is one of `action` or `formAction`. The form has the CSRF token of the browser in a hidden field, unless the
action has `csrf: false`. In a part of the page that goes after the headers of the answer, a script with the nonce of the
page keeps the token of a browser that had none. A page of `render` has the request when it is given its `ctx`. In any other
one there is no request to take the token from, and the error has the code `ERR_UI_CONTEXT`.

### `unsafeHTML`

```ts
function unsafeHTML(html: string): JSX.Element;
```

The only way to insert HTML without escaping (principle VI); flagged by `rt lint` (`lint::unsafe-html`) unless the argument is a literal or a `comptime` value.

### `Layout`

```ts
type Layout = Component<{ children: JSX.Element; ctx: Ctx }>;
```

The default export of `_layout.tsx` files. A layout goes inside those of the folders around its own, and may be `async`.

### `ErrorPageProps`

```ts
interface ErrorPageProps { readonly error: Error; readonly status: i32; readonly ctx: Ctx }
```

The props of the default export of an `_error.tsx`, which takes the place of the page when the page, its `loader` or a
layout below throws. The pages for a status, such as `_not-found.tsx`, and `_global-error.tsx` get them too. It is inside the layout of its own folder, and an error of that layout goes to the error page of the
folder around it. `status` is the one of an `HttpError`, and 500 for any other error. The answer has that status and the headers of
the `HttpError`, unless a part of the page has already gone. An error with a status from 500 on goes to the log and to `onRequestError`. An
error page does not wait: its component gives a `JSX.Element`. Without an error page, the error goes to the middleware
and then to the server.

### `Page`

```ts
type Page<D> = Component<{ data: D; ctx: Ctx }>;
```

The default export of a `.tsx` route; `D` is the awaited return type of its `loader`, without a `Response`. It may
declare only the props that it uses. A page without a `loader` has no `data`. The type of its `ctx` may name the parameters of
its address, `Ctx<{ id: i64 }>`, and an address whose texts are not of that type answers 404.

A page answers the `GET` of its address. The same file may export functions for the other methods, as an endpoint does.

### `loader`

```ts
export const loader: (ctx: Ctx<P>) => D | Promise<D>;
```

Exported by a `.tsx` route as a function or as a constant; runs on the server before rendering. It may throw an `HttpError`, and a `Response` that it returns, such as that of
`ctx.redirect`, is the answer.

### `Loader`

```ts
type Loader<P extends object, D> = (ctx: Ctx<P>) => D | Promise<D>;
```

The type of a `loader`, for one that is a constant.

### `render`

```ts
function render(element: JSX.Element, options?: { status?: i32; headers?: HeadersInit; ctx?: Ctx; stream?: boolean }): Response;
```

Renders a component tree to an HTML response outside route files. The status and the headers are those of `options`, since
they go before anything is rendered.

`ctx` is the request that the page answers. With it, what waits goes after the rest of the page, unless `stream` is `false`,
and the scripts and the styles that `rt:ui` writes have the nonce of the policy of the answer. Without it nobody knows the
nonce, and the usual policy would refuse them. So the page goes when all of it is known, and a `Script` or a `Font` inside is
an error with the code `ERR_UI_CONTEXT`.

### `renderToString`

```ts
function renderToString(element: JSX.Element): Promise<string>;
```

Waits for every `Suspense`; for emails and tests.

### `JSX.IntrinsicElements`

```ts
namespace JSX { interface IntrinsicElements { /* every HTML and SVG element with typed attributes */ } }
```

Attributes typed per element; `class` (also `className`), `style` as a string or a typed object, `on*` handlers only inside islands (`ui::client-only`).

The `currentTarget` of the event that a handler gets has the type of its element, so a program reads the field without a
conversion:

```tsx
<input value={name()} onInput={(event) => setName(event.currentTarget.value)} />
```

| Element | `currentTarget` | What it has, among others |
| --- | --- | --- |
| `input` | `HTMLInputElement` | `value`, `valueAsNumber`, `checked`, `files` |
| `textarea` | `HTMLTextAreaElement` | `value`, `selectionStart`, `selectionEnd` |
| `select` | `HTMLSelectElement` | `value`, `selectedIndex`, `selectedOptions` |
| `form` | `HTMLFormElement` | what `new FormData` takes |
| `button` | `HTMLButtonElement` | `name`, `value` |
| `details` | `HTMLDetailsElement` | `open` |
| `dialog` | `HTMLDialogElement` | `open`, `returnValue`, `close` |
| `video`, `audio` | `HTMLVideoElement`, `HTMLAudioElement` | `currentTime`, `paused`, `play` |
| The others of HTML | `HTMLElement` | `focus`, `blur` |
| Those of SVG | `SVGElement` | `focus`, `blur` |

A handler that is written apart gives the type of its event: `JSX.TargetInputEvent<HTMLInputElement>` for `onInput`,
`JSX.TargetKeyboardEvent<T>`, `JSX.TargetMouseEvent<T>` and `JSX.TargetSubmitEvent<T>` for those of the keyboard, the
mouse and `onSubmit`. `TargetPointerEvent`, `TargetWheelEvent`, `TargetDragEvent`, `TargetTouchEvent`, `TargetClipboardEvent`,
`TargetCompositionEvent`, `TargetToggleEvent`, `TargetAnimationEvent` and `TargetTransitionEvent` are those of the events with
that name, and `JSX.TargetEvent<T>` is that of the rest. `JSX.FormSubmitEvent` is that of `onSubmit` in a form.

`true` writes an attribute without a value, and `false`, `null` and `undefined` write none. In `aria-*`, `data-*`,
`contentEditable`, `draggable` and `spellcheck` both are written, as the texts `true` and `false`. A name with a hyphen that no element has, such as `data-id`, takes a value of any type that an attribute takes. The properties of a
`style` object are written in the order of their type, where one that sets several others comes before them. One whose
value has `;`, `{`, `}`, `<`, a control character, `url(`, `src(`, `image(`, `image-set(` or an escape before a `(` is left
out, because it could add a rule or ask another site for a file. An image of the background goes in a class, or in a `style` that is a string.
