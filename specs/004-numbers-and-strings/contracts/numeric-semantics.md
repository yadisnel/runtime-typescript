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
| `/` | `f64` | `f64` | `f64` |
| `%` | That type, sign of the dividend | `f64` | `f64` |
| `**` | `f64` | `f64` | `f64` |
| `& \| ^ << >> >>>` | That type, native width | `i32` (ECMAScript `ToInt32`) | `i32` |
| `< > <= >= === !==` | `boolean` | `boolean`, exact comparison | `boolean` |
