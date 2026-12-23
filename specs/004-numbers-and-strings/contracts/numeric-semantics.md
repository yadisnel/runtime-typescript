# Contract: numeric semantics

## Types

| Type | Size | Range | Literal rule |
| --- | --- | --- | --- |
| `i32` | 4 bytes | −2^31 to 2^31 − 1 | Integer in range |
| `i64` | 8 bytes | −2^63 to 2^63 − 1 | Integer in range; digits beyond 2^53 exact in rt |
| `u8` | 1 byte | 0 to 255 | Integer in range |
| `u32` | 4 bytes | 0 to 2^32 − 1 | Integer in range |
| `u64` | 8 bytes | 0 to 2^64 − 1 | Integer in range |
| `f32` | 4 bytes | IEEE 754 binary32 | Any; rounded to nearest |
| `f64`, `number` | 8 bytes | IEEE 754 binary64 | Any |

## Widening matrix (implicit, lossless)

| From \ To | `i32` | `i64` | `u32` | `u64` | `f32` | `f64` |
| --- | --- | --- | --- | --- | --- | --- |
| `u8` | yes | yes | yes | yes | yes | yes |
| `i32` | | yes | no | no | no | yes |
| `u32` | no | yes | | yes | no | yes |
| `i64` | no | | no | no | no | no |
| `u64` | no | no | no | | no | no |
| `f32` | no | no | no | no | | yes |

## Operator result types

| Operator | Same integer type | Integer and `f64` | `f64` and `f64` |
| --- | --- | --- | --- |
| `+ - *` | That type, overflow per FR-006 | `f64` | `f64` |
| `/` | `f64`; `f32` for two `f32` | `f64` | `f64` |
| `%` | That type, sign of the dividend; `ERR_DIV_ZERO` when the divisor is 0 | `f64` | `f64` |
| `**` | `f64` | `f64` | `f64` |
| `& \| ^ << >> >>>` | That type, native width | `f64` holding the ECMAScript result (`ToInt32`, and `ToUint32` for `>>>`) | The same |
| `< > <= >= === !==` | `boolean` | `boolean`, exact comparison | `boolean` |

Between two different integer types the operator works on the smallest type both widen to, and a shift gives the type of
the value it shifts. The number of bits to shift by is taken modulo the width of that type: 8, 32 or 64. With an `i64` or a `u64`, which `f64` does not hold, an operand of type `number` is
`num::mixed-operands`; comparisons take any two numeric types.

A numeric literal beside an operand of a native type has that type when it is one of its values: `width + 1` is an `i32`
when `width` is. So has one that a branch of `?:` gives when the other branch is of a native type: `start < 0 ? 0 : start` is an `i64` when
`start` is. The operands of an operator whose result is given to a native type take it in the same way, except those
of `/` and `**`.

The conversions of the widening matrix are made where a value is given to a variable, a parameter or a result. Inside
another type nothing is converted: an `i32[]` is not a `number[]`, because its elements are stored in 4 bytes.
