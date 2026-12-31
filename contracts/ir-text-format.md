# Contract: IR text format

A module is its header, its files, its declarations and its functions, in that order. Printing a module and parsing the
text gives the same module.

```text
module "src/sum.ts"
file "src/sum.ts"
shape 0 Point { x: f64, "a b"?: str }
union 0 = str | undefined
vtable 0 { area(struct<0>) -> f64 = @Point.area, name(struct<0>) -> str = abstract }
constant 0 { struct<0>(f64 0.5, absent), array<struct<0>>(object 0) }
global 0 @count: f64
global 1 extern @other.limit: f64
declare @other.scale(f64) -> f64
runtime rt_string_concat(str, str, i8) -> str safepoint nothrow

fn @sum(v0: array<i32>) -> i64 span(src/sum.ts:3:1) {
block0:
    v1 = iconst.i64 0
    v2 = iconst.i64 0
    jump block1(v1, v2)
block1(v3: i64, v4: i64):
    v5 = array_len v0
    v6 = icmp.slt v4, v5 span(4:9)
    branch v6, block2, block3
block2:
    v7 = load_elem v0, v4
    v8 = sext.i64 v7
    v9 = iadd.checked v3, v8 unwind block4 span(5:5)
    v10 = iconst.i64 1
    v11 = iadd.wrapping v4, v10
    preempt_check
    jump block1(v9, v11)
block3:
    return v3
block4(v12: ptr):
    throw v12
}
```

- `module "src/sum.ts" reads_throw` says that `load_elem` may throw in the module, and so may have an unwind block: some
  list of the program is read as one of fewer types than its elements have.
- The parameters of the function are the values of its entry block, `block0`, which has no parameters of its own.
  Blocks are numbered in the order they are written.
- The attribute `async.R.R` of a function that waits goes before its span: the regions of its promise and of its state,
  each one `heap` or `arena`.
- The body of a generator has the attribute `generator.R` there, with the region of its state. Its result is the type of
  the function that goes on with it.
- `local name v3` between the line of the function and `block0` says that the value holds the variable `name` of the
  source, for the debugger. `local name v3, 0, 1` says that the variable is in the field 1 of the object
  that the field 0 of the value holds. A variable that takes several values has a line for each one.
- `inlined @f span(src/f.ts:1:1) at(src/main.ts:4:5)` before the variables says that the function has the code of `f`,
  whose call was at the second place. The calls count from 1. `in 2` at the end of a span or of a `local` says that the
  code or the variable comes from the call 2, and at the end of `at` that the call was itself in that code.
- An instruction is written `[value =] name operands [unwind block] [span(line:column)]`. Its span is
  written when it differs from the one of the instruction before it, starting from the span of the function. It names
  the file, `span(src/other.ts:4:9)`, when the file is not the one of the function.
- `constant N` has some objects that refer to one another, the one that `load_constant` gives first. Each one is its
  type, a shape or an array, and between brackets the value of each field or element: `null`, `undefined`, an integer,
  `f32 0.5`, `f64 0.5`, `str "a"`, `bigint 12`, `decimal` with the 32 hexadecimal digits of its bits, `absent` for an
  optional field that is not present, `object 1` for the object of that place in the constant, and `member 0 …` for the value of a union.
- A name with characters other than letters, digits and `_ $ . / - + @ #` is written between double quotes. Inside
  quotes, `\"`, `\\`, `\n`, `\r`, `\t` and `\u{…}` are escapes; a lone surrogate is written `\u{d800}`.
- `fconst` writes the shortest decimal that reads back the same value, `inf`, `-inf` or `nan`; a NaN with other bits is
  `nan_` with its bits in hexadecimal.
- A `;` starts a comment that ends with the line.

| Instruction | Operands |
| --- | --- |
| `iconst.i64 5`, `fconst.f64 0.5`, `strconst "a"`, `bigconst 12`, `bytesconst "00ff"` | The value; for `bytesconst`, two hexadecimal digits for each byte |
| `load_constant 0` | The index of the constant |
| `iadd.checked.unsigned v1, v2` | Two values |
| `icmp.slt v1, v2`, `fcmp.lt v1, v2` | Two values; `eq`, `ne`, `slt`, `sle`, `sgt`, `sge`, `ult`, `ule`, `ugt` or `uge`, and `eq`, `ne`, `lt`, `le`, `gt` or `ge` |
| `sext.i64 v1`, `cast.struct<2> v1` | The type of the result, then the value |
| `alloc_heap struct<0>`, `alloc_heap array<i32>, v1`, `alloc_beside struct<0>, v1` | The type; the capacity of an array, or, beside, the value the object will hold |
| `alloc_place struct<0>, v1` | The type, and the place that the caller gives |
| `frame_space struct<0>, struct<1>` | The types of the objects that may go in the place |
| `load_field v1, 0`, `store_field.barrier v1, 0, v2`, `has_field v1, 1` | The object, the index of the field, the value |
| `load_elem v1, v2`, `store_elem v1, v2, v3`, `array_push v1, v2` | The array, the index, the value |
| `load_bytes.i32 v1, v2`, `load_bytes.be.f64 v1, v2`, `store_bytes.be v1, v2, v3` | The array of bytes, the place, the value; `.be` when the highest byte is the first |
| `array_truncate v1, v2` | The array, the new length |
| `load_global 0`, `store_global 0, v1` | The index of the global, the value |
| `make_union 0, 1, v1`, `union_tag v1`, `union_payload v1, 1` | The union, the index of the member, the value |
| `instance_of v1, struct<2>`, `checked_cast v1, struct<2>` | The object and the shape of the class |
| `shape_index v1, [struct<2>, struct<0>]` | The object and the shapes |
| `make_closure @f, v1` | The function and its environment, if it captures |
| `bind_closure v1, v2` | The closure and the object |
| `call @f(v1)`, `call_indirect v1(v2)`, `call_virtual v1, 0(v2)`, `call_runtime rt_x(v1)` | The callee and the arguments; for `call_virtual`, the receiver and the slot |
| `jump block1(v1)`, `branch v1, block1, block2(v2)` | The edges with their arguments |
| `switch v1, block9 [0: block1, 1: block2(v2)]` | The value, the default edge and the edge of each case |
| `return v1`, `throw v1`, `unreachable` | The value, if any |
| `suspend v1, block2(v3)` | The promise and the block to continue at |
| `begin block1(v3)` | The block of a generator to continue at when its function is called for the first time |
| `yield v1, block2(v3)`, `yield v1 to v2, block2(v3)` | The value given to the caller, the function that gets it when the generator is `async`, and the block to continue at |
| `promise_wait v1, v2, @f` | The promise, the state and the function that takes it |
| `promise_of v1, "(f64\|undefined)"` | The promise and the type of the value it was made with, as text; without it, whether an object shown as a promise is one |
| `promise_own` | None: the promise of the `async` function |
| `array_of v1, "f64"` | The object, a `ptr`, and the type of the elements an array was made with, as text |
| `promise_new.heap i64`, `promise_resolve v1, v2`, `promise_reject v1, v2` | The region and the type of the value; the promise and the value, absent for `void` |
| `promise_state v1`, `promise_value v1`, `promise_reason v1` | The promise |
