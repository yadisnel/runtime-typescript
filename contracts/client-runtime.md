# Contract: the code of the browser

What an island is in the browser.

## The page

The server writes each island like this:

```html
<rt-island data-i="/_a/likes.3f9a1c02.js#Likes" data-l="visible" data-n="likes" data-p='{"id":7}'>…</rt-island>
```

`data-i` has the module of the island and the name it exports, `data-l` the strategy, which is left out for `load`,
`data-n` the `name` of its options, which is left out without one, and `data-p` the props as JSON. An island with `load: "never"` has no `rt-island`: its HTML is that of any component. Inside
an island, each value that a program gives as a child is between the comments `<!--[-->` and `<!--]-->`, because a browser
joins two texts that follow one another.

An island with messages of `rt:i18n` has one more attribute, as in `data-t="es-MX /_a/likes.es.51d0a7f2.js"`: the language
of the page and the file with its texts in it, which is left out when the island has none. The file has only the texts that
the code of the island uses, and the runtime loads it at the same time as the module. A program may ask for a key that the
compiler does not know, or give its messages to another function; the file then has every text of those messages. A tree
with a spread or a computed value goes whole in the module.

A page with an island has one more script, `<script type="module" src="/_a/rt.<hash>.js"></script>`, and a
`modulepreload` for the module of each island with the strategy `load` and for the file with its texts.

## Modules

- Each module of the program that island code reaches is a module of the browser. The runtime is another one, with what
  the islands of the program use of `std/ui/client/`.
- In island code, `rt:ui` is `std/ui/client/mod.ts`. It exports the names of `std/ui/mod.ts` that an island may use, with
  the same types.
- In island code, the web classes and functions, `WebSocket` of `rt:ws` and `EventSource` of `rt:sse` are the globals of
  the browser, and `rt:num` and `rt:result` give what they give on the server. The integer operations of `rt:num` are
  those of `std/ui/client/num.ts`, which take the name of the type first: `idiv(a, b)` is `idiv("i32")(a, b)`.
- To add something to the browser, write `std/ui/client/<name>.ts` and export it from `std/ui/client/mod.ts`. If the
  server has it too, `std/ui/mod.ts` exports it with the same type. What no island uses is left out of the page.
- What runs on a page without a call, as the router does, exports `start(): void`. The list of `std/ui/client/start.ts`
  has it, with the condition that puts it in the page.
- A module of `std/ui/client/` is strict TypeScript. The globals of the browser that it may use are declared in
  `std/ui/client/dom.ts`.

## Signals

`signal`, `computed`, `effect`, `batch`, `untrack`, `onMount`, `onCleanup`, `store` and `resource` have the types.
Besides, a module of `std/ui/client/` has:

```ts
function root<T>(f: (dispose: () => void) => T): T;
```

Runs `f` as the owner of the effects that it makes. `dispose` ends them and runs their `onCleanup`. An island is a `root`.

```ts
function onError(f: (error: Error) => void): void;
```

What the owner does with an error of its effects. Without one, the error goes to the owner around it, and from the island
to `reportError`.

A component that throws when it is put in the page, or whose `onMount` throws, gives its error to the owner around it too.

An effect runs after the code that changes its signals, once for all of them. An effect that reads a value of a `computed`
runs only when that value changes.

## Islands

```ts
function claim(id: string): HTMLElement;
function hydrate(root: HTMLElement): Promise<void>;
function release(root: HTMLElement): void;
```

`hydrate` loads the module of `root`, reads its props and makes it interactive, without waiting for its strategy.
`release` ends its effects. A module that puts HTML in the page calls `scan(inside: ParentNode): void` for the islands of
that HTML, and `release` for each island that it takes out.

A field that the person changed before its island was interactive keeps the text, the tick or the option that it has, and
does not go back to the first value of its component. When the island starts, each changed field gets the events `input`
and `change`, so a handler that copies the field to a signal has the value that the page shows. A field that nobody
touched gets no event.

The state that a person can change is in a property of the element and not in its attribute: `value` of a field, the text of
a `textarea`, `checked`, `selected` and `muted`. The runtime writes both, so a signal that changes later has its value in
the page, whatever the person did before.

An island that is ready has the attribute `data-r`, and gets the event `rt:ready`, which bubbles.

## Code that changes under `rt dev`

The development client gives the page the event `rt:hmr`, whose `detail` is the `islands` of its message. An island that is
interactive ends, and its new code makes it again with these values:

- Each `signal` and each `store` that a declaration names, as in `const [count, setCount] = signal(0)`, has the value of
  the one with the same name in the same component or function of the island, when the type of the value is the same: its
  text without the names of the types. The first component of a kind takes the value of the first one, and so on.
- Those of a module have the value of the ones with the same name in that module.
- A field that the person changed has the same text, tick or option when the new code has one of the same element, `type`
  and `name` in the same order. A browser gives a file only to a person, so a field of type `file` is empty.

Only a value that could be a prop is kept, so a signal with a function or an object of a class begins again. So do
those of a component that waits for a value in its body. An island that
waits for its strategy takes the new code when it starts.

## Values that go through the network

`crates/rtc-client/src/props.rs` gives the functions that write and read the values of a type, for the props of an island
and for the inputs and the results:

```rust
/// Why a value of a type cannot go through the network.
pub struct NotSerializable { pub path: String, pub ty: TypeId }

pub fn check(program: &Program, types: &mut Interner, ty: TypeId) -> Result<(), NotSerializable>;
/// The expression of JavaScript that reads what `JSON.parse` gives for `ty`; none when it is the value already.
pub fn reader(program: &Program, types: &mut Interner, ty: TypeId) -> Option<Expr>;
/// The one that makes of a value of `ty` what `JSON.stringify` takes.
pub fn writer(program: &Program, types: &mut Interner, ty: TypeId) -> Option<Expr>;
```

| Type | JSON |
| --- | --- |
| `string`, `boolean`, `null` and the numbers of up to 32 bits | itself |
| `number`, `f32`, `f64` | itself; `NaN`, the infinities, `-0` and the integers over 2⁵³ − 1 are `{"$n": "<its text>"}` |
| `i64`, `u64`, `bigint` | a number, or its digits as a text or in `$n` when a `number` does not have the same value |
| `decimal` | a text with its digits |
| `Date` | its text in ISO 8601; `null` when it is not valid |
| `undefined` | left out of an object; `null` in a list |
| an array, a tuple, a `readonly` array | a list |
| `URL` | its text |
| `Uint8Array` | its bytes in base64 |
| `Map` | a list of pairs |
| `Set` | a list |
| an object | an object with its properties |
| a union | the value alone; one with two members that change and that `typeof` does not tell apart is refused |

These are the types `contracts/serializable.md` without the objects of the classes of a program, whose code the other
side may not have.

## Modules that an island loads

`import("./chart.ts")` in the code of an island gives the promise of the object of what the module exports. The path is a
text that is written there; a computed one is `strict::dynamic-import`. The module, with what only it imports, has files
of its own, which the browser asks for the first time that a call needs them. Modules that load each other have names
that change when the text of any of them does.

The call is in a function that the browser calls: a handler, `onMount`, `effect` or what they call. One in the top level
of a module, in a class outside its methods, in the value of a parameter, in a component that returns an element or in
code that no island has is `strict::dynamic-import`. On the server a function that loads a module throws an `Error` when
something calls it, and a module that only `import()` leads to does not run, although others import its types.

## Server functions

An import of a `query`, an `action` or a `stream` of a `*.server.ts` becomes a stub that the emitter asks for:

```rust
pub struct Stub { pub function: &'static str, pub url: String, pub input: TypeId, pub output: TypeId }

/// What an import of a module that runs only on the server is in the browser; none is `module::server-in-client`.
pub trait Stubs { fn stub(&self, file: usize, name: &str) -> Option<Stub>; }
```

In the browser it is `const like = <function>("<url>", writer, reader)`, where `function` is a name that
`std/ui/client/fn.ts` exports. `rtc-client` writes the call and its import. `fn.ts` has `useAction`,
`useQuery` and `useStream`, and the implementation of `Stubs`.

The browser never gets another part of a `*.server.ts`, whatever way leads to it: a name, a member of `import * as`, a
re-export of another module, `import "./x.server.ts"`, `import("./x.server.ts")` or an island declared there. Each one is
`module::server-in-client`, and an `import type` is right.

What a module of `std/` has only for the server is `ui::not-in-browser` at the import of the program that leads to it. There
is one error for each import, and none inside `std/`. A `query`, an `action`, a `formAction` or a `stream` in a module that
the browser runs has its error at the call, which asks for a `*.server.ts`. What only that function uses has none.
