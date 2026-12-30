# Contract: IR types and instructions

The IR lives in `crates/rtc-ir`. A module holds the shapes, the unions, the vtables and the module bindings its
functions name, the signatures of the functions of other modules and of the runtime functions it calls, and its own
functions. A back end needs nothing else to compile it.

## Types

| Type | Text | Meaning |
| --- | --- | --- |
| Integers | `i1`, `i8`, `i16`, `i32`, `u32`, `i64`, `u64` | Machine integers. The type says whether the value of a list, a field or a union has a sign (a `u8` is an `i8`), and an instruction says how it reads its operands |
| Floats | `f32`, `f64` | IEEE 754 |
| Collected pointer | `ptr` | Any object of the collected heap: a caught error, the environment of a closure that captures nothing |
| Raw pointer | `rawptr` | An address the collector does not own |
| String | `str` | A string |
| Big integer | `bigint` | A `bigint` |
| Unit values | `null`, `undefined` | The type of one value each; members of unions |
| Object | `struct<N>` | An object of shape `N` of the module |
| Union | `union<N>` | A value of one member of union `N` of the module |
| Array | `array<T>` | An array of `T` |
| Closure | `closure<(T, …) -> T>`, `closure<(T, rest array<T>) -> T>`, `closure<(this T, …) -> T>` | A code pointer and an environment |
| Promise | `promise<T>` | A promise of a `T` |
| No value | `void` | The result of a function that returns nothing |

The IR says what a union holds and `layouts.md` says how it is laid out: `union 0 = struct<3> | null` is one pointer, and
`union 1 = str | f64` is a tag with a payload.

A value of an object type is a `ptr`, since object types are structural and one of them admits objects of several
shapes. A field is reached through a `cast` to a shape that has it, which says that the object keeps the field at the
place that shape gives it. When the shapes of a type disagree (`ByShape`), the code asks with `instance_of`. An
object type that also takes a primitive is a union of `ptr` with the type of each one it takes: `{ length: number }` is
`ptr | str`.

A type with an index signature by number, such as `ArrayLike<T>`, is a `ptr` too. A read by index asks `array_of` for an
array of the elements that the type says, and the runtime for the element of any other list. In an object of a shape, the
index is compared with the names of the properties that are numbers. An index without a value gives `undefined`.

The caller of a closure whose last parameter is `rest` makes the array of the arguments from that place on. The value does
not tell it: the function of `make_closure` has an `array<T>` there, and the verifier takes two closures that differ only in
`rest` for the same type. A function that goes where the other form is asked for gets an adapter, which moves the arguments.

A tuple of fixed length is an object of a shape with a field for each element. One with optional elements or a rest element
is an array of the union of the types of its elements, with `undefined` when one is optional.

A function that declares the type of `this` takes it as its first parameter, written `this`, and its caller passes the
object it is called on, the first argument of `call`, `apply` or `bind`, or `undefined`. Two closures of which only one has
it are of different types. An adapter from one with `this` to one without passes `undefined`, which throws `ERR_BAD_CAST`
when the function does not take it; the other way round, the object goes to the environment of the closure with
`bind_closure`, as for a method read as a value.

A value of type `unknown` is a union with a member for each way to hold a value: `bigint | closure<(rawptr) -> void> | f64
| i1 | ptr | str | null | undefined`. Every object is its `ptr` and every function its closure, whose signature no function
of the source has: `typeof` tells it, and nothing calls it.

A value of type `object` is the union of the last two, `closure<(rawptr) -> void> | ptr`: a function is an `object` too.
An interface that only gives a name to an array type, `interface Row extends Array<string> {}`, is that `array<T>`.

A type whose only property is a required `[Symbol.iterator]` is a `struct<N>` whose shape is named `@iterable.` and the
type of its values. A value of the type is an object of that shape or any other object with an iterator, and
`instance_of` tells which. An object of the shape stands for an array, a tuple or a string, and its fields are the value
of the program, the list, and two functions that give the length of the list and the element at an index. The lowering
makes one where a list becomes an `Iterable`, and gives the value of the program back where the type becomes `unknown` or
another object type. In a union, an object of no other member belongs to the `Iterable`.

## Declarations of a module

| Declaration | Contents |
| --- | --- |
| `shape N name` | The fields in the order, inherited fields first, each with its type; `?` marks a field with a presence bit. `extends` names the shape of the superclass and `vtable` the vtable of the class |
| `union N` | The types of the members, in the order of their text with each shape by its name, `null` and `undefined` last: every module that has the union gives its members the same indices |
| `vtable N` | The slots in declaration order, each with its signature and the function that fills it, or `abstract`. `extends` names the superclass's vtable, whose slots come first |
| `constant N` | Objects made before the program runs, in read-only memory and shared by every core |
| `global N` | A module binding and its type, one copy per core; `extern` when another module defines it |
| `declare` | The signature of a function of another module |
| `runtime` | The signature of a runtime function; `safepoint` when it may allocate and `nothrow` when it never throws |

The functions of a class are `Class.@constructor`, `Class.method`, `Class.@get.name`, `Class.@set.name` and, for its
statics, the same names after `@static.`. The first parameter of a constructor, a method or an accessor that is
not static is the object. A constructor gives values to the fields of an object that `new` allocated, after the constructor of
the superclass. A slot has the signature of the class that declares the method first. An override with another
signature fills it through `Class.method.@as.First`, a function that converts the arguments and the result. A function
used as one of another signature goes through an `@adapter` in the same way.

A generic class has these functions once per list of type arguments, which its name carries: `Box<number>.@constructor`.

Each run of the declaration of a class written in a function makes another class. The value of the class is then an
object of the shape `Class.@class`, with what the class captures and its statics; its objects point to it in the hidden
field `@class.N`. The constructor takes it after the object, and the static members take it first. `instanceof`
compares that field.

`this` in a static member is the class the call names. A static member that uses it is lowered again for each class that
inherits it and is named to reach it, as `Class.@static.name.@of.Subclass`. A subclass reads a static field of its
superclass until the program writes it through the subclass: such a field has a place of its own in the subclass and a
flag, `@static.name.@own`, that says whether it was written.

A value whose type is a class of the module level without subclasses can only be that class, so its static members and its
`new` are those of the class.

The error classes are written in TypeScript, in the module `rt:errors.ts` that the checker adds to a program that
uses one, and are lowered like the classes of the program. Their shapes are called `@error.Class` and have the fields of
the error table, with the trace in the hidden field `@trace`, which `rt_error_capture` fills.

`this` as a type never reaches the IR: the checker puts the class in its place.

A property that a program gives to a function (`f.name = value` in the scope that declares `f`) is a variable called
`f.name`. The first statement that gives it declares it (JD-056). One that only ever holds a declared function is that
function, so a call of it is direct. A function seen through a type with properties is a closure without them.

A method read as a value is the closure `Class.method.@value`, which has no object: called, it throws `TypeError`
`ERR_NULL_ASSERTION` when the method uses `this`. A class used as a value is the closure `Class.@new`.
A generic class is the one of the type arguments that the constructor type expected of it gives, `Box<string>.@new`. Where
its own type is expected, as in `const box: typeof Box = Box`, it is the closure `Box.@generic` of type `closure<() -> null>`,
which has its static members and makes no objects: `new box(1)` is a compilation error.

## Instruction families

| Family | Instructions |
| --- | --- |
| Constants | `iconst`, `fconst`, `strconst`, `bigconst`, `bytesconst`, `load_constant`, `null`, `undefined` |
| Integer arithmetic | `iadd`, `isub`, `imul`, `idiv`, `irem`, each `checked` or `wrapping`, and `unsigned` when the operands are; `iadd.or_null`, `isub.or_null` and `imul.or_null` give a union of the type and `null`, which is `null` when the result does not fit |
| Float arithmetic | `fadd`, `fsub`, `fmul`, `fdiv`, `frem`, `fpow`, `fmin`, `fmax`, `fneg`, `fabs`, `fsqrt`, `ffloor`, `fceil`, `fwhole` |
| Bitwise | `band`, `bor`, `bxor`, `bnot`, `ishl`, `sshr`, `ushr`, `rotl`, `popcnt`, `clz`, `ctz`, `bswap`; the count of a shift or of a rotation is taken modulo the width |
| Conversions | `sext`, `uext`, `trunc`, `sitof`, `uitof`, `ftosi`, `ftoui`, `fext`, `ftrunc`, `toint` (ECMAScript `ToInt32`), `cast` (one pointer type to another, one closure type to another, or the bits of an integer as another of its width, unchecked) |
| Comparison | `icmp`, `fcmp`, `strcmp`, `streq`; `icmp.eq` and `icmp.ne` also compare the identity of two objects |
| Memory | `alloc_stack`, `alloc_arena`, `alloc_heap`, `alloc_beside`, `alloc_place`, `frame_space`, `load_field`, `store_field`, `has_field`, `load_elem`, `store_elem`, `load_bytes`, `store_bytes`, `array_len`, `array_push`, `array_truncate`, `load_global`, `store_global` |
| Unions and classes | `make_union`, `union_tag`, `union_payload`, `instance_of`, `checked_cast` |
| Closures | `make_closure`, `bind_closure` |
| Calls | `call`, `call_indirect`, `call_virtual`, `call_runtime`, each with an optional unwind edge |
| Control | `jump`, `branch`, `switch`, `return`, `throw`, `unreachable` |
| Generators | `begin`, `yield` |
| Async | `suspend`, `promise_wait`, `promise_new`, `promise_resolve`, `promise_reject`, `promise_state`, `promise_value`, `promise_reason` |
| Scheduling | `preempt_check`, `safepoint` |
| Debug | `breakpoint`; the `span` attached to every instruction |

- `idiv` and `irem` throw `ERR_DIV_ZERO` in both modes; the other integer operations throw only when `checked`.
- `checked_cast` gives the object as one of the class, or throws `ERR_BAD_CAST`; `null` and `undefined` are of no class.
- `cast.ptr` also takes a string, `null` and `undefined`, which are held as pointers. Of a closure, `cast.ptr` gives its
  environment, null when it captures nothing, and `cast.i64` the address of its code.
- `load_elem` and `store_elem` do not check the index: the lowering emits the check, so a pass can remove it.
- `load_bytes` and `store_bytes` read and write the bytes of a number of 8 to 64 bits at any place of an `array<i8>`, with no
  alignment. The lowest byte is the first one, or the highest with `.be`. They do not check the place either.
- `array_push` appends one element and grows the buffer when it is full. `array_truncate` lowers the length and keeps the
  buffer; the lowering checks that the new length is not above the one the array has.
- The buffer of the texts of a tagged template has one more element after its length, the array of the texts as written.
  The collector marks the whole buffer, and the array is frozen, so nothing writes over it.
- `alloc_stack`, `alloc_arena` and `alloc_heap` give an object with every field zeroed, so the collector can run before
  its fields are stored. `alloc_stack` takes only shapes, whose size is fixed. `alloc_arena` takes the heap when there is
  no arena, so a function that runs inside and outside requests has one version of each allocation.
- `frame_space struct<N>, struct<M>` is a place of the frame, a `rawptr`, for one object at a time of any of those
  shapes. A function that is called takes it as its first parameter and makes its object there with
  `alloc_place struct<N>, p`. Neither one is a safepoint, and the object lives until the caller ends or another object
  takes its place.
- `alloc_beside struct<N>, v` makes an object that will hold `v`, which came from code that knows where it lives, and
  `alloc_beside array<T>, v` an empty array that will hold `v` or, when `v` is a list, what `v` holds: in the
  arena when `v` points to one or to an object of `alloc_stack`, and else in the heap. The lowering uses it for the objects it adds by itself, which the analysis
  does not see: the environment of the function that adapts a closure to another type, and the object that holds a
  value of a recursive type.
- `store_field.barrier`, `store_elem.barrier` and `array_push.barrier` run the write barrier with the arena check.
  A store of a collected value without `barrier` is legal only into an object the same function allocated with
  `alloc_stack` or `alloc_arena`.
- The function of `make_closure` takes its environment as its first parameter: the shape of the captures, or `ptr`
  when it captures nothing. `call_indirect` passes the environment itself.
- `bind_closure` gives the closure with a `ptr` as its environment when it captures nothing, and the same closure when
  it has an environment. The code of a method read as a value takes the object from there; that of the other functions
  that capture nothing does not read it.
- `suspend p, blockN` ends a block of an `async` function. The function continues at `blockN`, whose first parameter is
  the value of the promise, or at its unwind edge with the reason of the rejection.
- The body of a generator returns a function, whose parameters and result are those of its type. `begin blockN` ends the
  code that runs when the generator is called, and `yield v, blockN` a call of that function, which returns `v`. The next
  call goes on at `blockN`, whose first parameters are its arguments. `yield v to t, blockN` calls `t(v)` once the state
  is saved, and the function returns nothing: `t` may go on with the generator. `return v` gives `v` and ends it. An
  error without an unwind edge leaves the call it is thrown in.
- `promise_wait p, s, @f` calls `f(s)` in a microtask once `p` is settled. `promise_state` is 0 for a pending promise, 1 for a
  fulfilled one and 2 for a rejected one; `promise_value` and `promise_reason` are read only in the last two.
- `js(number)` or `js(bigint)` on an instruction with 64-bit integers says how the island emitter computes it.
  It is `number` when the ranges of its values show that none leaves ±(2^53 − 1), and `bigint` in the other cases. The
  64-bit integers of an instruction, and those that an edge gives to its block, have the same representation. Those that
  other code sees are a `bigint`: parameters, results, fields, elements and bindings. So are the operands of an operation
  on bits. The integers of 32 bits or fewer have no mark, because a `number` has them all. The emitter adds 0 to a
  `number` that may be −0.
- `ftosi` and `ftoui` round towards zero, give 0 for a NaN and the nearest integer of the type for a value out of its
  range.
- Two shapes of a module with the same name are the same shape at run time, seen with fields of other types: the analysis gives
  one shape to the objects whose fields are held the same way, and a string and an array are both a pointer.

## Unwind edges

An instruction that can throw may carry `unwind blockN(…)`: the block that receives the error. The first parameter of
that block is the error, of type `ptr`, and the arguments of the edge fill the rest. Without an edge the error leaves
the function. The instructions that can throw are the calls, except `call_runtime` of a `nothrow` function, the
`checked` arithmetic, `idiv`, `irem`, `checked_cast`, `throw` and `suspend`. The value of the instruction does not exist in the unwind
block.

`catch` begins at an unwind block. A `finally` has one copy for each way out of its `try` that the code takes: its end, an
error, a `return`, and each statement that a `break` or a `continue` leaves. The copy of an error ends in `throw`. So the
path without errors runs no test of how it got to the `finally`.

## What the verifier checks

- The objects of a constant have a value of its type for each field that is not optional and for each element.
- Every shape, union, vtable, constant, global and function named exists, and the vtable of a subclass starts with the slots of
  its superclass.
- Every block is reachable, ends in its only terminator, and no edge goes to the entry block.
- Every value is defined once, and its definition dominates its uses.
- Every operand has the type its instruction takes, and every edge passes as many arguments as its block has parameters,
  with their types.
- Unwind edges are only on instructions that can throw.
- `suspend` is only in functions with the attribute `async` or `generator`, `promise_own` in those with `async`, and
  `begin` and `yield` in those with `generator`. The state machines replace them and the attributes, so the back end sees
  none of them.
- An object of `alloc_stack` is not returned, thrown, or stored anywhere, and stores of collected values carry
  `barrier` where the rule above asks for it.
- After the preemption pass, every cycle of blocks holds a `preempt_check`.
