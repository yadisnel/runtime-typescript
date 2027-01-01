# Contract: the strict-mode rules

Each row is a construct of TypeScript. Codes are those of the diagnostics catalogue. The suite has one accepted
program per accepted row and one rejected program per code.

## Accepted

| Construct | How rt compiles it |
| --- | --- |
| Primitive types `boolean`, `number`, `string`, `bigint`, `null`, `undefined`, `void`, `never` | Native values |
| Literal types and unions of literals | Constants; unions of literals as small integers |
| Interfaces and type aliases | Shapes known at compile time |
| Generics with constraints and defaults | Monomorphization |
| Mapped and conditional types (`Partial`, `Pick`, `Omit`, `Readonly`, `Required`, `Record<K, V>` with a literal-union `K`, `ReturnType`, `Parameters`, `Awaited`, user-defined ones) | Resolved to a concrete shape at each use |
| Template literal types | `string` with a compile-time check |
| Tuples and readonly tuples, with optional and rest elements | Structs with numbered fields; rest elements as an array field |
| Classes with declared fields, single inheritance, `abstract`, `implements`, `static` members and blocks, accessors, parameter properties, `readonly`, `#private`, `private`, `protected`, `override` | Structs, vtables for overridden methods |
| Object literals of a known type, getters and setters in them | Anonymous structs |
| Optional fields `x?: T` | Field with a presence bit or a nullable pointer |
| Discriminated unions | Tagged unions |
| Unions of primitives, `T \| null \| undefined` | Tagged value or nullable pointer |
| Narrowing: `typeof`, `instanceof`, `in` with a literal key, equality, type guards, assertion functions, control flow | Tag tests |
| Functions, arrows, default and rest parameters, overloads with one implementation | Native functions |
| Closures and higher-order functions | Struct of captures and a function pointer; inlined when possible |
| `async`, `await`, generators, async generators, `for await`, `using`, `await using` | Stackless state machines |
| Destructuring, array spread, template literals, tagged templates | Simple operations |
| Optional chaining, `??`, `??=`, `\|\|=`, `&&=`, `**`, bitwise operators, comma, `void` | Direct operations |
| `for`, `for…of`, `while`, `do…while`, `switch`, labels, `break` and `continue` with labels | Direct control flow |
| `try`, `catch`, `finally` | Zero-cost unwinding |
| Enums: numeric, string, `const`; reverse mapping of numeric enums | Constants and static tables |
| Index reads with a key of a literal or literal-union type | Field access or a switch |
| `as const`, `satisfies`, upcasts with `as` | Type-only |
| Non-null assertion `x!` | Checked; `TypeError` `ERR_NULL_ASSERTION` when null (JD-015) |
| `Symbol.iterator`, `Symbol.asyncIterator`, `Symbol.dispose`, `Symbol.asyncDispose`, `Symbol.toStringTag`, `Symbol.hasInstance` as method keys | Static protocol slots |
| `unique symbol` constants as keys | Static fields |
| `Object.keys`, `Object.values`, `Object.entries`, `Object.freeze` on fixed shapes | Static arrays; freeze is type-only |
| `import.meta.url`, `import.meta.filename`, `import.meta.dirname` | Compile-time constants |
| Standard decorators applied by module-level functions | Applied once per core at module initialization |
| Static imports and exports, `export *`, re-exports, type-only imports, circular imports | Module graph; temporal dead zone checked (`ReferenceError` `ERR_TDZ`) |
| `debugger` | Stops at its line when a debugger traces the process, and does nothing else; a release build has no code for it |
| `new.target` in constructors | Compile-time class id |
| JSX with `jsxImportSource: "rt:ui"` | Calls of `rt:ui` |

## Accepted with limits

| Construct | Limit | Code beyond the limit |
| --- | --- | --- |
| Object spread `{ ...a, b }` | Resulting type known | `strict::object-spread` |
| `unknown` | Narrowed by a guard before any use other than passing it on | `strict::unknown-use` |
| `unknown` inside a generic instantiation | Never reaches a value position | `strict::unknown-escape` |
| `JSON.parse` result | Narrowed with `typeof`, `Array.isArray`, `in` then field reads | `strict::unknown-use` |
| Top-level `await` | `src/main.ts`, `rt run` scripts, tests | `strict::top-level-await` |
| `import()` with a literal | Client code only | `strict::dynamic-import` |
| `as` downcast to a subclass or a union member | The compiler inserts a checked cast (`TypeError` `ERR_BAD_CAST`) | `strict::unchecked-cast` for any other cast |
| Class decorator | Returns a class of the same shape | `strict::decorator-shape` |
| Generic instantiation depth | 64 | `strict::generic-depth` |
| `==` and `!=` | One side is `null` or `undefined` | `strict::loose-equality` |
| String conversion of objects (`${obj}`, `String(obj)`) | The object has a `toString`, a `[Symbol.toPrimitive]` or a `[Symbol.toStringTag]`, or it is a plain object (`"[object Object]"`) | `strict::object-coercion` |
| Arithmetic on objects | Never | `type::other` (TS2362, TS2363, TS2365) |

## Rejected

| Construct | Code | Suggested rewrite |
| --- | --- | --- |
| `any` (annotation, inference, `as any`) | `strict::any` | The concrete type, or `unknown` narrowed by a guard |
| An `any` inside a type given where another type is: `Promise<any>` as `Promise<Box>`, and the same in a list, a map, a property, the result of a function or the constraint of a type parameter; an `any` given as a list, a promise, a map or a type with a property that holds objects | `strict::any` | The type where the value comes out: `(error): Box => error` |
| A member, a call, arithmetic, `<`, `>` or `for…of` on a value that the library gives as `any`: `error.message` in `promise.catch((error) => error.message)` | `strict::any` | `error instanceof Error ? error.message : ""`. Where a type is asked for, the value is checked when the program runs (JD-103). It is reported once the program has no other error, because an expression with an error has this type too |
| Index with a dynamic key on an object (`obj[k]`, `k: string`) | `strict::dynamic-key` | `HashMap<K, V>` from `rt:collections` |
| A key of an object literal that is no single literal or constant symbol: `{ [name]: 1 }` with `name: string`, `{ ...form, [field]: value }` with `field: "a" \| "b"` | `strict::dynamic-key` | `HashMap<K, V>` for the first; `const next = { ...form }; next[field] = value` for the second |
| Index signatures `{ [k: string]: T }`, in a class too, and `Record<string, T>` | `strict::index-signature` | `HashMap<string, T>` |
| `push`, `pop`, `shift`, `unshift` or `splice` of a tuple, called or read, a write of its `length`, and a write at an index that is any `number`: `pair.push(1)`. A tuple with optional elements or with a rest takes them | `strict::tuple-size` | An array, or a new one: `[...pair, 1]` |
| A tuple where an array that can be written is asked for, alone or inside another type: `[number, number]` as `number[]`, `[number, number][]` as `number[][]` | `strict::tuple-as-array` | `[...pair]`, or `readonly number[]` where it is asked for |
| The name of a module as a value, with `import * as shapes`: `draw(shapes)`, `const { area } = shapes` | `strict::module-value` | `shapes.area` |
| `delete obj.x` | `strict::delete` | Declare the field optional and set it to `undefined`, or use a map |
| Adding a property not in the type | `strict::add-property` | Declare the field, optional if needed |
| An interface that extends an array type and adds a property to it | `strict::array-property` | An object type with the array in a field |
| `lists.concat(list)` with an element of `lists` that is an array, or may be one, whose elements `lists` does not take: `[[1]].concat([2])` | `strict::concat-elements` | `[...lists, list]`, or `lists.concat([list])` |
| `eval`, indirect `eval` | `strict::eval` | None: rt has no code evaluation |
| `new Function`, `Function` constructor | `strict::function-constructor` | None |
| `with` | `strict::with` | Name the object explicitly |
| `Proxy`, `Reflect` | `strict::proxy` | Classes, composition, or a map |
| `X.prototype`, and `value.constructor` outside of `value.constructor === X`. `Object.prototype.toString.call(value)` stays | `strict::prototype` | `value.method()`, `value.constructor === X` or `value instanceof X` |
| Prototype mutation (`__proto__`, `Object.setPrototypeOf`, `X.prototype.m = …`, `Object.defineProperty`), and the members of `Object` that read a prototype, a descriptor or whether an object can change (`create`, `getPrototypeOf`, `getOwnPropertyNames`, `seal` and the rest) | `strict::prototype` | Composition or a subclass |
| `Object.fromEntries`, `Object.groupBy` | `strict::index-signature` | `HashMap<string, T>` |
| A method of `Object` that a type declares, called or read on a constant whose literal or class has none: `const sized: { valueOf(): unknown } = {}; sized.valueOf()`. A call of `toString` or `toLocaleString` without arguments gives the text | `strict::inherited-member` | The method written in the object or in its class |
| `value.hasOwnProperty(name)` and `value.propertyIsEnumerable(name)` where no type of the program declares them | `strict::inherited-member` | `Object.hasOwn(value, name)`, or `Object.prototype.hasOwnProperty.call(value, name)` |
| Members of Annex B of ECMAScript (`substr`, `escape`, `getYear`, `__defineGetter__`) | `strict::annex-b` | The member that replaces it |
| A type or a value of the library of TypeScript that rt does not have (`XMLHttpRequest`, `document`, `localStorage`) | `strict::missing-library` | The module of rt that does the same, when there is one |
| `Object.assign` onto an object that exists, with a list of objects, `Object.assign({}, ...list)`, or with a last value for a field that the type of the result does not say, as a `string \| number` after a `number` | `strict::object-assign` | Object spread to a new object of a known type |
| `require`, `import x = require()`, `export =` | `strict::require` | Static `import` |
| Imports with a computed path | `strict::dynamic-import` | Static `import` |
| `namespace` and `module` blocks | `strict::namespace` | ES modules |
| `var` | `strict::var` | `let` or `const` |
| `arguments`, and `f.arguments` and `f.caller` of a function | `strict::arguments` | Rest parameters |
| `this` outside a class method, accessor, constructor, a getter or setter of an object literal, a function that declares its type or an arrow inside them. A method of an object literal has no `this` unless it declares it | `strict::free-this` | Pass the value as a parameter, name the constant that holds the object, or write a class |
| `for…in` | `strict::for-in` | `for…of` over `Object.keys(obj)` or over a map |
| `new Array(n)` without elements, array holes `[1, , 3]` | `strict::array-holes` | `Array.from({ length: n }, f)` or `new Array<T>(n).fill(v)` |
| Types `Function`, `Object`, `{}` as value types | `strict::opaque-type` | A function type, an object type or `unknown` |
| Mixins and class factories (a function returning a class) | `strict::class-factory` | Composition or generics |
| A static member read of a value that may hold several classes (`shape.sides` with `shape: typeof Shape`, when another class extends `Shape`), or that may be something else (`typeof Shape \| null`). A type parameter counts as the type it extends. The name of the class, `this`, and a name whose type is a class of a module that no other extends say which one it is. Also a class given where an object with properties is asked for: `const o: { sides: number } = Shape`, or for a `T extends { sides: number }` | `strict::class-value` | The name of the class, or an object with the values |
| A spread of a class, and the rest of a pattern that takes one apart (`const { unit, ...others } = Shape`) | `strict::object-spread` | `{ unit: Shape.unit }` |
| A spread of an object of a class of the library that has methods and is no error, `{ ...new Map() }`, also in `Object.assign({}, map)`. In JavaScript the copy has none of its members, and the type says that it has them | `strict::object-spread` | `new Map(map)`, or an object with the values that the program reads |
| An object literal with a generic method, `{ first<T>(items: T[]): T { … } }`, also as an interface that has one: `const mock: Crypto = { … }`. One whose type parameters are only the types of whole parameters, `has<S>(value: S): boolean`, is accepted | `strict::generic-member` | A class with the method, which `implements` the interface |
| A generic function read without a call where nothing tells its types, `const held = same`, and a generic method of a class, of an object or of the library (`Array.from`, `Response.json`) read the same way or taken out with a pattern | `strict::generic-member` | `const held: (value: number) => number = same`, or a function that calls it |
| Writing a method of a class of the program or of the library, `account.close = f` or `promise.then = f`, or a function of a global, `Promise.resolve = f`, and a field of a subclass with the name of an inherited method, `override close = () => {}` | `strict::method-write` | A field that holds the function, `close: () => void = …`, or a subclass with the method |
| `experimentalDecorators`, legacy decorators, decorator metadata emit | `strict::legacy-decorator` | Standard decorators |
| Symbols other than the well-known ones and `unique symbol` constants | `strict::symbol` | A string literal key or a class field |
| Writes to `globalThis` | `strict::global-write` | A module-level binding |
| `globalThis` as a value: an alias, an argument, `Object.keys(globalThis)`, `globalThis[key]`. `globalThis.name`, `"name" in globalThis` and `typeof globalThis` are constants of the program | `strict::global-object` | The name of the global |
| `Array`, `Intl`, `JSON`, `Math`, `Object`, `Promise`, `console`, `setInterval`, `setTimeout` or `structuredClone` as a value: `const tools = Math`, `{ JSON }`, `class List extends Array` | `strict::global-object` | A member, `Math.max` or `const { max } = Math`; a function that calls the global |
| A method of a string, a number, an array, a promise or a function read without a call (`[].slice.call(x)`, `promise.then.bind(promise)`, `const { then } = promise`), a generic one of the library (`map.get`), a static one of `Promise` (`Promise.all.call(C, list)`), `from` and `of` of a typed array, and `Array.of.call(C)`, `Array.from.call(C, list)` and `Array.fromAsync.call(C, list)`. A name in brackets is the same as after a dot (`list["slice"]`). `typeof` of one is `"function"` | `strict::detached-method` | A call on the object, `Array.from(x)`, or an arrow function that calls it |
| The `length` or the `name` of a function that the program does not name: of a parameter, a field or an element of a list. Also a function given where an object with properties is asked for: `const o: { length: number } = handler` | `strict::function-constant` | The number or the name beside the function |
| `label:` on a non-loop statement used with `continue` | `strict::label` | Restructure the loop |
| Getters and setters with side effects on module-level shared data | `strict::shared-mutation` | Keep mutable state per core |
| Throwing a value that is not an `Error` | `strict::throw-non-error` | `throw new Error(…)` or a subclass |
