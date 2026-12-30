# Contract: values from texts

A path parameter, a value of a query and a field of a form come as a name and a text. `std/web/texts.ts` makes the
type that the program declares from them. `rt:validate` does not export it: the router imports it.

```ts
function madeOfTexts<T>(names: readonly string[], values: readonly string[]): T;
function madeOfValues<T>(names: readonly string[], values: readonly unknown[]): T;
function requiredNames<T>(): readonly string[];
```

`names` and `values` have the same length, and a name may come more than once. `T` is an object type. Each property takes
the texts of its name, which are the ones of the table of `contracts/router.md`:

| Type | Texts |
| --- | --- |
| `string` | any text |
| `i32`, `i64`, `u8`, `u32`, `u64` | decimal digits without a zero before them, with a `-` in a signed type, in the range of the type |
| `number`, `f64`, `f32` | a number as JSON writes it |
| `boolean` | `true` and `false` |
| a literal, a member of an enum | its text, which for a number is the one that `String` gives |
| a union | the first member that has the text, in the order of messages, with `string` the last |
| `T[]` | every text of the name, in order; none gives an empty array |
| `T \| undefined`, an optional property | absent when the name is |

An `i64` and a `u64` have every digit of the text. The refinements are checked after, on the value, and those of `T` itself
on the whole object. `-0` is no integer.

Anything wrong throws a `ValidationError` with every issue. A text that its type does not have gives the issue that the text
itself has in `validate`: `type`, or `enum` when the type has only literals. A name that is not there gives `required`, and one that comes twice for a type that is no list gives
`type` with `array` as what was received. A name that `T` does not have is ignored.

`madeOfValues` makes a new `T` whose properties have the values of their names as they are, without a check: whoever calls it
knows that each one is of the type of its property, as the checker does for `Ctx.set`. A function has to come from a
variable of the same type as the property, because nothing in it says how it is called. An `i64` or a `u64` in
`values` keeps its digits (`contracts/layouts.md`). The types may be any, and so may
classes, functions and collections, and `T` may be an intersection. The values are the same objects and not copies. The first
value of a name that comes twice counts, and a name that `T` does not have is ignored. A property without a name has
`undefined`: an optional one is absent, and one whose type has no `undefined` throws `TypeError` with code `ERR_BAD_CAST`.

`requiredNames` gives the names of the properties of `T` that are neither optional nor admit `undefined`, in the order of
the type, for the states that `middleware` checks. The types of the properties may be any. An intersection has the names of its
parts, and `object` has none. A symbol, an index signature and a private name are no names. The file also exports
`ValidationError`.

## What the compiler knows

`rtc_analysis::text_forms::text_fields(program, types, ty)` gives the name of each property of `ty`, whether it may be absent
and whether it takes a list. When some type has no text, it gives the name of its property and the type: `null`,
`unknown`, an object, a tuple, an array of arrays, or any type without a validator. For a `ty` that is no object type, the
name is empty. The router reports it as `route::parameter` for the parameters of a path and for a query. The type of a body may have
such properties, since the same handler reads JSON and forms: any text of one gives the issue that its type has for a text.
