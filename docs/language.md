# The language

rt compiles a strict subset of TypeScript. Its compiler has to know the type of every value, because it gives each object
a fixed place in memory. Most code that passes `tsc --strict` changes little. Code that depends on dynamic objects has to
be written in another way.

`rt check` finds what rt does not accept, and `rt explain <code>` shows a program with the error and one without it.
[The rules](../contracts/strict-rules.md) are in one table.

## What you can use

Classes, generics, unions, narrowing, closures, `async` and `await`, generators, destructuring, decorators of ECMAScript,
`using`, enums, JSX and modules compile. The library has `Array`, `Map`, `Set`, `Date`, `Intl`, `RegExp`, `JSON`, typed arrays,
`fetch`, streams, `URL` and `crypto`.

## What does not compile

| Instead of | Write |
| --- | --- |
| `any` | The type, or `unknown` with a check |
| `Record<string, T>` and `obj[key]` with any key | `Map<string, T>`, or `HashMap` of `rt:collections` |
| `delete obj.x` | An optional field set to `undefined` |
| `a == b` | `a === b`; `x == null` compiles |
| `throw "text"` | `throw new Error("text")` |
| `for (const k in obj)` | `for (const k of Object.keys(obj))` |
| `var`, `arguments`, `namespace`, `require` | `const`, rest parameters and modules |
| `eval`, `new Function`, `Proxy`, `Reflect`, `with` | Nothing: a compiled program has no interpreter |

## Numbers

`number` is the one of JavaScript. `i32`, `i64`, `u8`, `u32`, `u64`, `f32` and `f64` are native types: an integer has no
decimals and an `i64` keeps all its digits. When an integer does not fit, a development build throws an error and a
release build takes the lowest bits. [`rt:num`](../contracts/api-rt-num.md) has the conversions and the operations that say
what to do when the result does not fit, and `decimal` for money.

## Checks while the program runs

`JSON.parse` gives an `unknown`. To get a typed value, ask for it: `ctx.body<NewItem>()` in a request or `json.parse<T>()`
of `rt:json` anywhere else check the value against the type. A downcast with `as` is checked too, and `x!` throws when
`x` is `null` or `undefined`.

## Cores

The program runs once on each core, and a core never sees the memory of another. A variable of a module has a value for
each core, so a counter or a cache of a module counts only the requests of its core. Keep what all of them share in a
database, in `rt:cache` or in Redis, and use `rt:core` to send work or messages to another core.

## Packages

Packages of npm do not run on rt, because they expect Node and dynamic objects. When you import a well-known one, the
error [names what rt has in its place](../contracts/npm-alternatives.md). rt has its own packages, with `rt add` and
`rt publish`; there is no public registry yet. A project can also call [crates of Rust and libraries of
C](../contracts/ffi-calls.md).
