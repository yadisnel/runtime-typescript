# Contract: runtime error codes

The registry of `code` values. Each specification that throws a new code adds its row here in the same change; the
test `crates/rtc-tests/tests/error_codes.rs` checks that every code thrown by `std/`, `rt-std-*`, the runtime and
compiled code is in this table with its class and
that no code is listed twice.

| Code | Class | Thrown by | Meaning |
| --- | --- | --- | --- |
| `ERR_INT_OVERFLOW` | `RangeError` | 004 | Integer overflow in a development build |
| `ERR_DIV_ZERO` | `RangeError` | 004, 010, 022 | Integer division by zero |
| `ERR_NOT_FINITE` | `RangeError` | 022 | `NaN` or infinity converted to an integer |
| `ERR_SYMBOL_CONVERSION` | `TypeError` | 019 | A symbol where a string or a number is needed |
| `ERR_STRING_TOO_LONG` | `RangeError` | 004 | String over 2^32 − 1 bytes |
| `ERR_INDEX_GAP` | `RangeError` | 003 | Write beyond the end of an array |
| `ERR_NULL_ASSERTION` | `TypeError` | 003 | `x!` on `null` or `undefined` |
| `ERR_BAD_CAST` | `TypeError` | 003 | Checked downcast failed |
| `ERR_TDZ` | `ReferenceError` | 003 | Binding read before initialization |
| `ERR_STACK_OVERFLOW` | `RangeError` | 005 | Recursion exhausted the core's stack |
| `ERR_UNHANDLED_REJECTION` | `Error` | 005 | Wraps a non-error rejection reason in logs |
| `ERR_BIGINT_RANGE` | `RangeError` | 010 | `bigint` result over 2^20 bits, a negative exponent, or a count of bits for `asIntN` or `asUintN` that is no index |
| `ERR_BIGINT_SYNTAX` | `SyntaxError` | 010 | `BigInt` of a text that is not an integer |
| `ERR_NOT_INTEGER` | `RangeError` | 010 | `BigInt` of a number with decimals, a `NaN` or an infinity |
| `ERR_CODE_POINT` | `RangeError` | 010 | `String.fromCodePoint` with a value that is no code point |
| `ERR_NORMAL_FORM` | `RangeError` | 019 | `normalize` with a form that is not `NFC`, `NFD`, `NFKC` or `NFKD` |
| `ERR_LOCALE` | `RangeError` | 019 | Tag of a locale that is not well formed |
| `ERR_REPEAT_COUNT` | `RangeError` | 010 | `repeat` with a negative or infinite count |
| `ERR_DIGITS` | `RangeError` | 010 | `toFixed` or `toExponential` with a count of digits outside 0 to 100, `toPrecision` with one outside 1 to 100 |
| `ERR_RADIX` | `RangeError` | 010 | `toString` with a radix outside 2 to 36 |
| `ERR_URI` | `URIError` | 010 | `encodeURI` or a relative of a lone surrogate, or `decodeURI` or a relative of an escape that is not of UTF-8 |
| `ERR_BASE32` | `SyntaxError` | 027 | Malformed base32 input |
| `ERR_BASE64` | `SyntaxError` | 019, 027 | Malformed base64 input |
| `ERR_COOKIE` | `TypeError` | 033 | A name, an attribute or a date that no cookie has, or a cookie that browsers refuse |
| `ERR_CORE_STOPPED` | `Error` | 030 | The target core stopped during `submitTo` |
| `ERR_CRYPTO_AUTH` | `CryptoError` | 046 | Authentication tag or signature did not verify |
| `ERR_CRYPTO_INPUT` | `CryptoError` | 046 | Invalid input or parameter to a primitive |
| `ERR_CRYPTO_KEY` | `CryptoError` | 046 | Invalid or unusable key |
| `ERR_CRYPTO_RANDOM` | `CryptoError` | 046 | The system gave no random bytes |
| `ERR_DATE_INVALID` | `RangeError` | 019 | `toISOString` or `toJSON` of an invalid `Date` |
| `ERR_DECIMAL_RANGE` | `RangeError` | 022 | `decimal` value beyond 28 digits |
| `ERR_DESTINATION_BLOCKED` | `TypeError` | 034 | Outbound request to a destination the policy refuses |
| `ERR_DETACHED` | `TypeError` | 019 | A view of an `ArrayBuffer` that was transferred or is now too short for it |
| `ERR_DNS_NOTFOUND` | `NetError` | 032 | The name is not in the DNS or has no records of the type |
| `ERR_DNS_NO_SERVER` | `NetError` | 032 | Every DNS server failed or did not answer in time |
| `ERR_EMPTY_REDUCE` | `TypeError` | 019 | `reduce` or `reduceRight` of an empty array or typed array without an initial value |
| `ERR_ENCODING_INVALID_DATA` | `TypeError` | 021 | Invalid bytes for the encoding with `fatal: true` |
| `ERR_ENV_MISSING` | `Error` | 039 | Required environment variable missing |
| `ERR_FS_UNSAFE_REMOVE` | `FsError` | 031 | Removal of `/`, the project root or a folder that contains it |
| `ERR_FORMAT` | `SyntaxError` | 025 | Template of `format` that is malformed, or that asks for an argument or a field that is not given |
| `ERR_HEX` | `SyntaxError` | 019, 027 | Malformed hexadecimal input |
| `ERR_HTTP` | `HttpError` | 033 | An error of a program that is the answer to its request |
| `ERR_HTTP_STATUS` | `RangeError` | 033 | A status of an `HttpError` that is not one of an error |
| `ERR_INDEX_RANGE` | `RangeError` | 019, 023, 024 | Index outside an array, a collection or a buffer |
| `ERR_INTL_VALUE` | `RangeError`, `TypeError` | 019 | Locale, option or value that a constructor of `Intl` or one of its members does not take |
| `ERR_INT_RANGE` | `RangeError` | 022 | Value outside the range of an integer type |
| `ERR_INVALID_PATH` | `TypeError` | 031 | Path that is empty or has a NUL byte |
| `ERR_JSON_BIGINT` | `TypeError` | 019 | `JSON.stringify` of a value with a `bigint` |
| `ERR_JSON_CYCLE` | `TypeError` | 019 | `JSON.stringify` of a value that holds itself |
| `ERR_JSON_DEPTH` | `SyntaxError` | 026 | JSON nested deeper than 512 levels |
| `ERR_JSON_NO_TEXT` | `TypeError` | 019 | `JSON.stringify` of `undefined`, a function or a value whose `toJSON` gives one (JD-048) |
| `ERR_JSON_SYNTAX` | `SyntaxError` | 026 | Text that is not JSON |
| `ERR_JSON_UTF8` | `SyntaxError` | 026 | Invalid UTF-8 in JSON bytes |
| `ERR_JWKS_UNAVAILABLE` | `Error` | 047 | JSON Web Key Set unreachable past its cache |
| `ERR_MIGRATION_CHANGED` | `SqlError` | 036 | An applied migration file changed |
| `ERR_NATIVE_PANIC` | `Error` | 060 | A Rust panic inside an exported native function |
| `ERR_NOT_CLONEABLE` | `TypeError` | 019 | `structuredClone` of a value that is not serializable |
| `ERR_NOT_INTERACTIVE` | `Error` | 039 | Prompt without a terminal |
| `ERR_NOT_RESIZABLE` | `TypeError` | 019 | `resize` of an `ArrayBuffer` without `maxByteLength` |
| `ERR_NUM_PARSE` | `SyntaxError` | 022, 029 | String is not a number of the requested type |
| `ERR_OUT_OF_MEMORY` | `RangeError` | 011 | The core cannot allocate within its limit |
| `ERR_REGEX_STEPS` | `RangeError` | 056 | Regular expression exceeded its step limit |
| `ERR_REGEX_SYNTAX` | `SyntaxError` | 025 | Invalid regular expression |
| `ERR_SMTP_TLS_REQUIRED` | `Error` | 050 | SMTP server without TLS while TLS is required |
| `ERR_SQL_CONNECTION` | `SqlError` | 036 | Database connection lost |
| `ERR_SQL_DECODE` | `SqlError` | 036 | A column does not decode into the row type |
| `ERR_SQL_NO_ROWS` | `SqlError` | 036 | `one()` found no row |
| `ERR_SQL_TOO_MANY_ROWS` | `SqlError` | 036 | `one()` found several rows |
| `ERR_TEMPLATE` | `SyntaxError` | 025 | Template of `Template.compile` that is malformed |
| `ERR_TEST_SKIP` | `Error` | 055 | A test tried to skip itself |
| `ERR_TIMEOUT` | `TimeoutError` | 030 | A timeout elapsed |
| `ERR_TIME_RANGE` | `RangeError` | 028 | Date beyond the supported range |
| `ERR_TLS_CERT` | `NetError` | 032 | Certificate validation failed |
| `ERR_TLS_HANDSHAKE` | `NetError` | 032 | TLS handshake failed |
| `ERR_TZ_GAP` | `RangeError` | 028 | Local time inside a daylight saving gap with `reject` |
| `ERR_TZ_UNKNOWN` | `RangeError` | 028 | Unknown time zone identifier |
| `ERR_UNEXPECTED_END` | `RangeError` | 024 | Read past the end of a buffer |
| `ERR_UNWRAP` | `TypeError` | 029 | `unwrap` on an error or `none` |
| `ERR_UPDATE_TAG_CONTEXT` | `Error` | 066 | `updateTag` outside a server action |
| `ERR_VIEW_MUTATED` | `TypeError` | 024 | A buffer was written after `Bytes.view` (development builds) |
