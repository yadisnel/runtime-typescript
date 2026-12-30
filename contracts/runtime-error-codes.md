# Contract: runtime error codes

The registry of `code` values. Each specification that throws a new code adds its row here in the same change; the
test `crates/rtc-tests/tests/error_codes.rs` checks that every code thrown by `std/`, `rt-std-*`, the runtime and
compiled code is in this table with its class and
that no code is listed twice.

| Code | Class | Thrown by | Meaning |
| --- | --- | --- | --- |
| `ERR_CSV` | `SyntaxError` | 027 | Text that is not CSV, a row with other columns, or a delimiter or quote that cannot be one |
| `ERR_CSV_VALUE` | `TypeError` | 027 | A value that has no text in CSV |
| `ERR_I18N_KEY` | `RangeError` | 049 | A key that no message has |
| `ERR_I18N_PLACEHOLDER` | `TypeError` | 049 | A variable of a message that is missing or of another type |
| `ERR_I18N_SYNTAX` | `SyntaxError` | 049 | Text that is not a message of ICU MessageFormat |
| `ERR_INT_OVERFLOW` | `RangeError` | 004 | Integer overflow in a development build |
| `ERR_DIV_ZERO` | `RangeError` | 004, 010, 022 | Integer division by zero |
| `ERR_NOT_FINITE` | `RangeError` | 022 | `NaN` or infinity converted to an integer |
| `ERR_SYMBOL_CONVERSION` | `TypeError` | 019 | A symbol where a string or a number is needed |
| `ERR_STRING_TOO_LONG` | `RangeError` | 004 | String over 2^32 − 1 bytes |
| `ERR_INDEX_GAP` | `RangeError` | 003 | Write beyond the end of an array |
| `ERR_NULL_ASSERTION` | `TypeError` | 003 | `x!` on `null` or `undefined` |
| `ERR_BAD_CAST` | `TypeError` | 003 | Checked downcast failed |
| `ERR_TDZ` | `ReferenceError` | 003 | Binding or field read before it has a value |
| `ERR_STACK_OVERFLOW` | `RangeError` | 005 | Recursion exhausted the core's stack |
| `ERR_UNHANDLED_REJECTION` | `Error` | 005 | Wraps a non-error rejection reason in logs |
| `ERR_BIGINT_RANGE` | `RangeError` | 010 | `bigint` result over 2^20 bits, a negative exponent, or a count of bits for `asIntN` or `asUintN` that is no index |
| `ERR_BIGINT_SYNTAX` | `SyntaxError` | 010 | `BigInt` of a text that is not an integer |
| `ERR_NOT_INTEGER` | `RangeError` | 010 | `BigInt` of a number with decimals, a `NaN` or an infinity |
| `ERR_CHANNEL_CLOSED` | `Error` | 030 | A `send` to a channel that is closed, or that closes before the value has a place |
| `ERR_CHANNEL_TYPE` | `TypeError` | 030 | A `channel` whose name has messages of another type on this core, or that is open there with a server and here without one |
| `ERR_CLI_USAGE` | `Error` | 039 | Arguments that a command does not take |
| `ERR_CACHE_PROFILE` | `RangeError` | 066 | `life` with the name of a profile that `rt.toml` does not have |
| `ERR_CACHE_TAG_CONTEXT` | `Error` | 066 | `cacheTag` outside a cached function |
| `ERR_CODE_POINT` | `RangeError` | 010 | `String.fromCodePoint` with a value that is no code point |
| `ERR_NORMAL_FORM` | `RangeError` | 019 | `normalize` with a form that is not `NFC`, `NFD`, `NFKC` or `NFKD` |
| `ERR_LOCALE` | `RangeError` | 019 | Tag of a locale that is not well formed |
| `ERR_REPEAT_COUNT` | `RangeError` | 010 | `repeat` with a negative or infinite count |
| `ERR_DIGITS` | `RangeError` | 010 | `toFixed` or `toExponential` with a count of digits outside 0 to 100, `toPrecision` with one outside 1 to 100 |
| `ERR_RADIX` | `RangeError` | 010 | `toString` with a radix outside 2 to 36 |
| `ERR_URI` | `URIError` | 010 | `encodeURI` or a relative of a lone surrogate, or `decodeURI` or a relative of an escape that is not of UTF-8 |
| `ERR_BAD_CRON` | `RangeError` | 044 | Text that is not a cron schedule |
| `ERR_BASE32` | `SyntaxError` | 027 | Malformed base32 input |
| `ERR_BASE64` | `SyntaxError` | 019, 027 | Malformed base64 input |
| `ERR_BLOCKING` | `Error` | 046 | The blocking pool did not run some slow work: its queue is full, or the runtime stopped |
| `ERR_COOKIE` | `TypeError` | 033 | A name, an attribute or a date that no cookie has, or a cookie that browsers refuse |
| `ERR_CORE_STOPPED` | `Error` | 030 | The target core stopped during `submitTo` |
| `ERR_CRYPTO_AUTH` | `CryptoError` | 046 | Authentication tag or signature did not verify |
| `ERR_CRYPTO_INPUT` | `CryptoError` | 046 | Invalid input or parameter to a primitive |
| `ERR_CRYPTO_KEY` | `CryptoError` | 046 | Invalid or unusable key |
| `ERR_CRYPTO_RANDOM` | `CryptoError` | 046 | The system gave no random bytes |
| `ERR_CSRF` | `FnError` | 044 | A request to an action from another site, or without the CSRF token of its browser |
| `ERR_DATE_INVALID` | `RangeError` | 019 | `toISOString` or `toJSON` of an invalid `Date` |
| `ERR_DECIMAL_RANGE` | `RangeError` | 022 | `decimal` value beyond 28 digits |
| `ERR_DESTINATION_BLOCKED` | `TypeError` | 034 | Outbound request to a destination the policy refuses |
| `ERR_DETACHED` | `TypeError` | 019 | A view of an `ArrayBuffer` that was transferred or is now too short for it |
| `ERR_DNS_NOTFOUND` | `NetError` | 032 | The name is not in the DNS or has no records of the type |
| `ERR_DNS_NO_SERVER` | `NetError` | 032 | Every DNS server failed or did not answer in time |
| `ERR_EMPTY_REDUCE` | `TypeError` | 019 | `reduce` or `reduceRight` of an empty array or typed array without an initial value |
| `ERR_ENCODING_INVALID_DATA` | `TypeError` | 021 | Invalid bytes for the encoding with `fatal: true` |
| `ERR_ENV_MISSING` | `Error` | 039 | Required environment variable missing |
| `ERR_BODY_USED` | `TypeError` | 021 | A second read of the body of a request or of a response |
| `ERR_ENCODING_NOT_SUPPORTED` | `RangeError` | 021 | A label that names no encoding |
| `ERR_FETCH_FAILED` | `TypeError` | 021 | A request of `fetch` that its scheme, a redirect or the network leaves without an answer |
| `ERR_FORM_DATA` | `TypeError` | 021 | A body that is not a form of its type |
| `ERR_EXPECTATION` | `ExpectationError` | 055 | A value that is not what a test expects |
| `ERR_FN_PRIVATE` | `TypeError` | 044 | The URL of a server function that no `*.server.ts` file exports |
| `ERR_FS_UNSAFE_REMOVE` | `FsError` | 031 | Removal of `/`, the working folder or a folder that contains it |
| `ERR_FORMAT` | `SyntaxError` | 025, 028 | Template of `format` that is malformed, or that asks for an argument or a field that is not given; pattern of a date with a field that the value does not have |
| `ERR_HEX` | `SyntaxError` | 019, 027 | Malformed hexadecimal input |
| `ERR_DOM_EXCEPTION` | `DOMException` | 021 | An operation of a web interface that cannot be done; its `name` says why |
| `ERR_HTTP` | `HttpError` | 033 | An error of a program that is the answer to its request |
| `ERR_HTTP_CLIENT_CONFIG` | `NetError` | 034 | A proxy, an address block or another option that `httpClient` cannot use |
| `ERR_HTTP_PROTOCOL` | `NetError` | 034 | The answer of a server breaks HTTP or ends before its time |
| `ERR_HTTP_REDIRECT` | `NetError` | 034 | More redirects than `followRedirects`, or one to a URL that is not of HTTP |
| `ERR_SSE_TYPE` | `TypeError` | 035 | An answer to `sseClient` that has no events |
| `ERR_WS_ARGUMENT` | `NetError`, `RangeError` | 035 | A code or a reason that the end of a WebSocket cannot have, or a ping that is too long |
| `ERR_WS_CLOSED` | `NetError` | 035 | A message to a WebSocket that this side ended |
| `ERR_WS_HANDSHAKE` | `NetError` | 035 | The server did not start the WebSocket |
| `ERR_HTTP_PROXY` | `NetError` | 034 | A proxy did not open the tunnel to the server |
| `ERR_HTTP_STATUS` | `RangeError` | 033 | A status of an `HttpError` that is not one of an error |
| `ERR_INDEX_RANGE` | `RangeError` | 019, 023, 024, 030 | Index outside an array, a collection or a buffer, or a negative capacity |
| `ERR_INTL_VALUE` | `RangeError`, `TypeError` | 019 | Locale, option or value that a constructor of `Intl` or one of its members does not take |
| `ERR_INT_RANGE` | `RangeError` | 022 | Value outside the range of an integer type |
| `ERR_INVALID_ARG_TYPE` | `TypeError` | 021 | A chunk of a stream that is not of the type it takes |
| `ERR_INVALID_ARG_VALUE` | `RangeError`, `TypeError` | 021 | A value that a web interface does not take, as the size of a chunk or a compression format |
| `ERR_INVALID_FILE_URL_HOST` | `TypeError` | 031 | `file:` URL with a host |
| `ERR_INVALID_FILE_URL_PATH` | `TypeError` | 031 | `file:` URL with an escaped slash in its path |
| `ERR_INVALID_IP_ADDRESS` | `TypeError` | 032 | Text that is no IP address or no block of them |
| `ERR_INVALID_PATH` | `TypeError` | 031, 066 | Path that is empty or has a NUL byte, or one of `revalidatePath` that does not start with one `/` |
| `ERR_INVALID_STATE` | `TypeError` | 021 | An operation that the state of a stream does not let |
| `ERR_INVALID_URL` | `TypeError` | 021 | Text that is no URL |
| `ERR_INVALID_URL_PATTERN` | `TypeError` | 021 | `URLPattern` with text that is no pattern, or with a base URL apart from the parts |
| `ERR_INVALID_URL_SCHEME` | `TypeError` | 031 | URL of another scheme where a `file:` URL is needed |
| `ERR_JOB_LEADER` | `RangeError` | 044 | `jobs.leader` with a backend that the program does not have |
| `ERR_JOB_NAME` | `RangeError` | 044 | Name of a job that is wrong or that another job has |
| `ERR_JSON_BIGINT` | `TypeError` | 019 | `JSON.stringify` of a value with a `bigint` |
| `ERR_JSON_CODEC` | `TypeError` | 026 | A codec whose `rename` or `case` gives two fields the same name |
| `ERR_JSON_CYCLE` | `TypeError` | 019 | `JSON.stringify` of a value that holds itself |
| `ERR_JSON_DEPTH` | `SyntaxError` | 026 | JSON nested deeper than 512 levels |
| `ERR_JSON_NO_TEXT` | `TypeError` | 019 | `JSON.stringify` of `undefined`, a function or a value whose `toJSON` gives one (JD-048) |
| `ERR_JSON_SYNTAX` | `SyntaxError` | 026 | Text that is not JSON |
| `ERR_JSON_UTF8` | `SyntaxError` | 026 | Invalid UTF-8 in JSON bytes |
| `ERR_JWKS_UNAVAILABLE` | `JwksError` | 047 | JSON Web Key Set unreachable past its cache |
| `ERR_JWT_ALGORITHM` | `JwtError` | 047 | Algorithm of a token refused, or of another key |
| `ERR_JWT_CLAIM` | `JwtError` | 047 | Claim of a token of another type or value |
| `ERR_JWT_EXPIRED` | `JwtError` | 047 | Token past its `exp` |
| `ERR_JWT_MALFORMED` | `JwtError` | 047 | Text that is no JSON Web Token |
| `ERR_JWT_NOT_YET_VALID` | `JwtError` | 047 | Token before its `nbf` |
| `ERR_JWT_SIGNATURE` | `JwtError` | 047 | Token that no key signed |
| `ERR_METRIC` | `TypeError` | 053 | A metric with a wrong name, labels or buckets, or used with labels that it does not declare |
| `ERR_LOG_LEVEL` | `TypeError` | 038 | A text of levels, of `RT_LOG` or of `configureLog`, with a word that is no level |
| `ERR_LOG_OUTPUT` | `Error` | 038 | A file of the log that does not open |
| `ERR_OAUTH_DENIED` | `OAuthError` | 047 | Sign-in that the person or the provider did not allow |
| `ERR_OAUTH_ID_TOKEN` | `OAuthError` | 047 | Sign-in without an ID token, or with one of another sign-in |
| `ERR_OAUTH_PROVIDER` | `OAuthError` | 047 | Request that the provider refused, or answer that is not one of OAuth |
| `ERR_OAUTH_STATE` | `OAuthError` | 047 | Return of a sign-in that did not start in this browser |
| `ERR_PASSKEY_CEREMONY` | `PasskeyError` | 047 | Answer of a passkey of another ceremony, site or page, or without the person |
| `ERR_PASSKEY_COUNTER` | `PasskeyError` | 047 | Passkey whose count of signatures does not go on |
| `ERR_PASSKEY_RESPONSE` | `PasskeyError` | 047 | Answer of a passkey that is not well formed, or of an algorithm that there is not |
| `ERR_PASSKEY_SIGNATURE` | `PasskeyError` | 047 | Answer of a passkey that its key did not sign |
| `ERR_SESSION_TOO_LARGE` | `SessionError` | 047 | Session that does not fit in a cookie |
| `ERR_MIGRATION` | `SqlError` | 036 | The files of the migrations are not the ones that were applied, or have no order |
| `ERR_MIGRATION_CHANGED` | `SqlError` | 036 | An applied migration file changed |
| `ERR_NATIVE` | `Error` | 060 | A job of a native function that the pool of threads refused |
| `ERR_NATIVE_PANIC` | `Error` | 060 | A Rust panic inside an exported native function |
| `ERR_NOT_CLONEABLE` | `TypeError` | 019 | `structuredClone` of a value that is not serializable |
| `ERR_NOT_COMPTIME` | `Error` | 015 | A function of `rt:comptime` called outside a build |
| `ERR_NOT_SENDABLE` | `TypeError` | 030 | Something for another core has no copy and its type did not say so, as the `cause` of an error; so does an argument or a result of a cached function (066) |
| `ERR_NOT_INTERACTIVE` | `Error` | 039 | Prompt without a terminal |
| `ERR_NATS_CLOSED` | `NatsError` | 037 | The client is closed |
| `ERR_NATS_CONFIG` | `NatsError` | 037 | A server, a name, a key of a bucket or an option that the client cannot use |
| `ERR_NATS_FULL` | `NatsError` | 037 | Too many bytes wait for a connection, or for a server that is slow to read them |
| `ERR_NATS_HEADER` | `NatsError` | 037 | A header with a line break, or a colon in its name |
| `ERR_NATS_JETSTREAM` | `NatsError` | 037 | JetStream refused the request, or a consumer gives no more messages |
| `ERR_NATS_NO_REPLY` | `NatsError` | 037 | `respond` to a message that says no subject for a reply |
| `ERR_NATS_NO_RESPONDERS` | `NatsError` | 037 | Nobody hears the subject of a request, or no stream has the one of a message |
| `ERR_NATS_PAYLOAD` | `NatsError` | 037 | A message longer than the server takes |
| `ERR_NATS_PROTOCOL` | `NatsError` | 037 | Bytes of the server that are not of NATS |
| `ERR_NATS_SERVER` | `NatsError` | 037 | The server refused the login or closed the connection, with its reason |
| `ERR_NATS_SLOW_SUBSCRIBER` | `NatsError` | 037 | A subscriber left 64 MiB of messages without reading |
| `ERR_NATS_SUBJECT` | `NatsError` | 037 | A subject with an empty part, a space, or a wildcard where there are none |
| `ERR_NOT_RESIZABLE` | `TypeError` | 019 | `resize` of an `ArrayBuffer` without `maxByteLength` |
| `ERR_NUM_PARSE` | `SyntaxError` | 022, 029 | String is not a number of the requested type |
| `ERR_OUT_OF_MEMORY` | `RangeError` | 011 | The core cannot allocate within its limit |
| `ERR_OUT_OF_RANGE` | `RangeError` | 021 | A number outside what a web interface takes, as the time of `AbortSignal.timeout` |
| `ERR_PERMITS` | `RangeError` | 030 | A semaphore without permits, or a request for a number of permits that it never has |
| `ERR_REDIRECT_HOST` | `TypeError` | 033 | Redirect to another host that the program has not allowed |
| `ERR_REDIS_CLOSED` | `RedisError` | 037 | The client is closed |
| `ERR_REDIS_COMMAND` | `RedisError` | 037 | A command that changes the connection, as `SELECT` or `SUBSCRIBE`, which other commands share |
| `ERR_REDIS_CONFIG` | `RedisError` | 037 | A URL or options that `redis.connect` or a command cannot use |
| `ERR_REDIS_NO_MASTER` | `RedisError` | 037 | No Sentinel gives a master, or no node of the cluster has the slot of a key |
| `ERR_REDIS_PROTOCOL` | `RedisError` | 037 | Bytes of the server that are not of RESP3, or a reply of another command |
| `ERR_REDIS_REPLY` | `RedisError` | 037 | The server refused the command or the login; `serverMessage` has its answer |
| `ERR_REDIS_SLOW_SUBSCRIBER` | `RedisError` | 037 | A subscriber left 64 MiB of messages without reading |
| `ERR_REGEX_STEPS` | `RangeError` | 056 | Regular expression exceeded its step limit |
| `ERR_REGEX_SYNTAX` | `SyntaxError` | 025 | Invalid regular expression |
| `ERR_IMAGE_INPUT` | `StorageError` | 051 | Bytes that are not an image that rt reads |
| `ERR_IMAGE_OPTIONS` | `StorageError` | 051 | A side below 1, or a quality out of 1 to 100 |
| `ERR_IMAGE_TOO_LARGE` | `StorageError` | 051 | An image of more than 100 megapixels, or a side that its format does not have |
| `ERR_MAIL_ADDRESS` | `MailError` | 050 | A text that is not an address of mail |
| `ERR_MAIL_CONFIG` | `MailError` | 050 | A port, a DKIM key or another option that `mail.smtp` cannot use |
| `ERR_MAIL_MESSAGE` | `MailError` | 050 | A message without recipients, or with a wrong header or file |
| `ERR_SMTP_LOGIN` | `MailError` | 050 | The SMTP server has no way to log in that fits the options |
| `ERR_SMTP_PROTOCOL` | `MailError` | 050 | Bytes of the server that are not of SMTP |
| `ERR_SMTP_REFUSED` | `MailError` | 050 | The SMTP server refused the message, the login or the connection; `status` has its answer |
| `ERR_SMTP_TLS_REQUIRED` | `MailError` | 050 | SMTP server without TLS while TLS is required |
| `ERR_SOCKET_BAD_PORT` | `RangeError` | 032 | A port that is not between 0 and 65535 |
| `ERR_SQL_CLOSED` | `SqlError` | 036 | The database, the connection or the transaction ended |
| `ERR_SQL_CONNECTION` | `SqlError` | 036 | Database connection lost |
| `ERR_SQL_DATABASE` | `SqlError` | 036 | `rt.toml` has no database with the name, or the database is of another kind |
| `ERR_SQL_DECODE` | `SqlError` | 036 | A column does not decode into the row type |
| `ERR_SQL_IDENTIFIER` | `SqlError` | 036 | `sql.id` got a text that is no name |
| `ERR_SQL_NO_ROWS` | `SqlError` | 036 | `one()` found no row |
| `ERR_SQL_PARAMETER` | `SqlError` | 036 | A value that the database does not keep, or more parameters than it takes |
| `ERR_SQL_QUERY` | `SqlError` | 036 | The database refused the query |
| `ERR_SQL_TOO_MANY_ROWS` | `SqlError` | 036 | `one()` found several rows |
| `ERR_STORAGE_CALL` | `Error` | 051 | A change of an image that its thread did not end |
| `ERR_STORAGE_CLOSED` | `Error` | 051 | A bucket, an upload or an object that is not open, as one that ended |
| `ERR_STORAGE_CONFIG` | `Error` | 051 | The options of a bucket have no sense, or half a key |
| `ERR_STORAGE_CREDENTIALS` | `Error` | 051 | Nobody gives the keys of a bucket, or who should give them does not |
| `ERR_STORAGE_DENIED` | `Error` | 051 | The storage does not let those keys do that |
| `ERR_STORAGE_FILE` | `Error` | 051 | The disk of a local bucket failed |
| `ERR_STORAGE_KEY` | `Error` | 051 | A key that is empty, too long or has `.` or `..` between its slashes |
| `ERR_STORAGE_NETWORK` | `Error` | 051 | The storage did not answer after four attempts |
| `ERR_STORAGE_NOT_FOUND` | `Error` | 051 | There is no such bucket, or no object to copy |
| `ERR_STORAGE_OPTIONS` | `Error` | 051 | A range, a time, a header or a size that is not right |
| `ERR_STORAGE_SERVER` | `Error` | 051 | The storage answered with another error |
| `ERR_STORAGE_SIGNATURE` | `Error` | 051 | A signed address of a local bucket is not right or its time is over |
| `ERR_TELEMETRY` | `TypeError` | 053 | A setting of the traces or of the reports of errors that cannot be used, by its name: the endpoint, the protocol, the sampler, a list or a time |
| `ERR_TEMPLATE` | `SyntaxError` | 025 | Template of `Template.compile` that is malformed |
| `ERR_TEST_BROWSER` | `Error` | 055 | a browser does not start, ends or cannot do what a test asks |
| `ERR_TEST_SERVER` | `Error` | 055 | `testServer` cannot open the application, or its server is closed |
| `ERR_TEST_SKIP` | `Error` | 055 | A test tried to skip itself |
| `ERR_TIMEOUT` | `TimeoutError` | 030 | A timeout elapsed |
| `ERR_TIME_PARSE` | `SyntaxError` | 028 | Text that is not a date, a time or a duration in the format asked |
| `ERR_TIME_RANGE` | `RangeError` | 028 | Date or time that the calendar does not have, or an instant or a duration beyond the supported range |
| `ERR_TLS_CERT` | `NetError` | 032 | Certificate validation failed |
| `ERR_TLS_CONFIG` | `NetError` | 032 | A certificate, key or CRL cannot be read, or the options are refused |
| `ERR_TLS_HANDSHAKE` | `NetError` | 032 | TLS handshake failed |
| `ERR_TLS_KEY_LIMIT` | `NetError` | 032 | The key of a TLS 1.2 connection cannot protect more data |
| `ERR_TZ_GAP` | `RangeError` | 028 | Local time that the clocks of the zone jump over or show twice, with `reject` |
| `ERR_TZ_UNKNOWN` | `RangeError` | 028 | Unknown time zone identifier |
| `ERR_UI_CONTEXT` | `Error` | 042 | A component that asks for what is around it after its first `await`, or that nobody renders |
| `ERR_UNEXPECTED_END` | `RangeError` | 024 | Read past the end of a buffer |
| `ERR_UNKNOWN_REFINEMENT` | `Error` | 048 | Validation of a type whose `Custom` refinement nobody has declared |
| `ERR_UNWRAP` | `TypeError` | 029 | `unwrap` on an error or `none` |
| `ERR_UPDATE_TAG_CONTEXT` | `Error` | 066 | `updateTag` outside a server action |
| `ERR_MSGPACK` | `SyntaxError` | 027 | Bytes that are not one value of MessagePack |
| `ERR_MSGPACK_VALUE` | `TypeError` | 027 | A value that has no form in MessagePack |
| `ERR_PROTOBUF` | `SyntaxError` | 027 | Bytes that are not a message of Protocol Buffers |
| `ERR_PROTOBUF_VALUE` | `TypeError` | 027 | A value that its field of Protocol Buffers does not hold |
| `ERR_UTF16` | `SyntaxError` | 027 | Bytes that are not of whole UTF-16 units |
| `ERR_VALIDATION` | `Error` | 048 | A value is not of the type that `validate` was asked for. The `FnError` for the input of a server function (044) has this code too |
| `ERR_VIEW_MUTATED` | `TypeError` | 024 | A buffer was written after `Bytes.view` (development builds), or resized or transferred (every build) |
