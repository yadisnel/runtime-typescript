# Contract: runtime error codes

The `code` of each error that rt throws, with its class. The test `crates/rtc-tests/tests/error_codes.rs` checks that
every code of `std/`, `rt-std-*`, the runtime and compiled code is in this table, and that none is listed twice.

| Code | Class | Meaning |
| --- | --- | --- |
| `ERR_CSV` | `SyntaxError` | Text that is not CSV, a row with other columns, or a delimiter or quote that cannot be one |
| `ERR_CSV_VALUE` | `TypeError` | A value that has no text in CSV |
| `ERR_I18N_KEY` | `RangeError` | A key that no message has |
| `ERR_I18N_PLACEHOLDER` | `TypeError` | A variable of a message that is missing or of another type |
| `ERR_I18N_SYNTAX` | `SyntaxError` | Text that is not a message of ICU MessageFormat |
| `ERR_INT_OVERFLOW` | `RangeError` | Integer overflow in a development build |
| `ERR_DIV_ZERO` | `RangeError` | Integer division by zero |
| `ERR_NOT_FINITE` | `RangeError` | `NaN` or infinity converted to an integer |
| `ERR_SYMBOL_CONVERSION` | `TypeError` | A symbol where a string or a number is needed |
| `ERR_STRING_TOO_LONG` | `RangeError` | String over 2^32 − 1 bytes |
| `ERR_INDEX_GAP` | `RangeError` | Write beyond the end of an array |
| `ERR_NULL_ASSERTION` | `TypeError` | `x!` on `null` or `undefined` |
| `ERR_BAD_CAST` | `TypeError` | Checked downcast failed |
| `ERR_TDZ` | `ReferenceError` | Binding or field read before it has a value |
| `ERR_STACK_OVERFLOW` | `RangeError` | Recursion exhausted the core's stack |
| `ERR_BIGINT_RANGE` | `RangeError` | `bigint` result over 2^20 bits, a negative exponent, or a count of bits for `asIntN` or `asUintN` that is no index |
| `ERR_BIGINT_SYNTAX` | `SyntaxError` | `BigInt` of a text that is not an integer |
| `ERR_NOT_INTEGER` | `RangeError` | `BigInt` of a number with decimals, a `NaN` or an infinity |
| `ERR_CHANNEL_CLOSED` | `Error` | A `send` to a channel that is closed, or that closes before the value has a place |
| `ERR_CHANNEL_TYPE` | `TypeError` | A `channel` whose name has messages of another type on this core, or that is open there with a server and here without one |
| `ERR_CLI_USAGE` | `Error` | Arguments that a command does not take |
| `ERR_CACHE_PROFILE` | `RangeError` | `life` with the name of a profile that `rt.toml` does not have |
| `ERR_CACHE_TAG_CONTEXT` | `Error` | `cacheTag` outside a cached function |
| `ERR_CODE_POINT` | `RangeError` | `String.fromCodePoint` with a value that is no code point |
| `ERR_NORMAL_FORM` | `RangeError` | `normalize` with a form that is not `NFC`, `NFD`, `NFKC` or `NFKD` |
| `ERR_LOCALE` | `RangeError` | Tag of a locale that is not well formed |
| `ERR_REPEAT_COUNT` | `RangeError` | `repeat` with a negative or infinite count |
| `ERR_DIGITS` | `RangeError` | `toFixed` or `toExponential` with a count of digits outside 0 to 100, `toPrecision` with one outside 1 to 100 |
| `ERR_RADIX` | `RangeError` | `toString` with a radix outside 2 to 36 |
| `ERR_URI` | `URIError` | `encodeURI` or a relative of a lone surrogate, or `decodeURI` or a relative of an escape that is not of UTF-8 |
| `ERR_BAD_CRON` | `RangeError` | Text that is not a cron schedule |
| `ERR_BASE32` | `SyntaxError` | Malformed base32 input |
| `ERR_BASE64` | `SyntaxError` | Malformed base64 input |
| `ERR_BLOCKING` | `Error` | The blocking pool did not run some slow work: its queue is full, or the runtime stopped |
| `ERR_COOKIE` | `TypeError` | A name, an attribute or a date that no cookie has, or a cookie that browsers refuse |
| `ERR_CORE_STOPPED` | `Error` | The target core stopped during `submitTo` |
| `ERR_CRYPTO_AUTH` | `CryptoError` | Authentication tag or signature did not verify |
| `ERR_CRYPTO_INPUT` | `CryptoError` | Invalid input or parameter to a primitive |
| `ERR_CRYPTO_KEY` | `CryptoError` | Invalid or unusable key |
| `ERR_CRYPTO_RANDOM` | `CryptoError` | The system gave no random bytes |
| `ERR_CSRF` | `FnError` | A request to an action from another site, or without the CSRF token of its browser |
| `ERR_DATE_INVALID` | `RangeError` | `toISOString` or `toJSON` of an invalid `Date` |
| `ERR_DECIMAL_RANGE` | `RangeError` | `decimal` value beyond 28 digits |
| `ERR_DESTINATION_BLOCKED` | `TypeError` | Outbound request to a destination the policy refuses |
| `ERR_DETACHED` | `TypeError` | A view of an `ArrayBuffer` that was transferred or is now too short for it |
| `ERR_DNS_NOTFOUND` | `NetError` | The name is not in the DNS or has no records of the type |
| `ERR_DNS_NO_SERVER` | `NetError` | Every DNS server failed or did not answer in time |
| `ERR_EMPTY_REDUCE` | `TypeError` | `reduce` or `reduceRight` of an empty array or typed array without an initial value |
| `ERR_ENCODING_INVALID_DATA` | `TypeError` | Invalid bytes for the encoding with `fatal: true` |
| `ERR_ENV_MISSING` | `Error` | Required environment variable missing |
| `ERR_BODY_USED` | `TypeError` | A second read of the body of a request or of a response |
| `ERR_ENCODING_NOT_SUPPORTED` | `RangeError` | A label that names no encoding |
| `ERR_FETCH_FAILED` | `TypeError` | A request of `fetch` that its scheme, a redirect or the network leaves without an answer |
| `ERR_FORM_DATA` | `TypeError` | A body that is not a form of its type |
| `ERR_EXPECTATION` | `ExpectationError` | A value that is not what a test expects |
| `ERR_FN_PRIVATE` | `TypeError` | The URL of a server function that no `*.server.ts` file exports |
| `ERR_FS_UNSAFE_REMOVE` | `FsError` | Removal of `/`, the working folder or a folder that contains it |
| `ERR_FORMAT` | `SyntaxError` | Template of `format` that is malformed, or that asks for an argument or a field that is not given; pattern of a date with a field that the value does not have |
| `ERR_HEX` | `SyntaxError` | Malformed hexadecimal input |
| `ERR_DOM_EXCEPTION` | `DOMException` | An operation of a web interface that cannot be done; its `name` says why |
| `ERR_HTTP` | `HttpError` | An error of a program that is the answer to its request |
| `ERR_HTTP_CLIENT_CONFIG` | `NetError` | A proxy, an address block or another option that `httpClient` cannot use |
| `ERR_HTTP_PROTOCOL` | `NetError` | The answer of a server breaks HTTP or ends before its time |
| `ERR_HTTP_REDIRECT` | `NetError` | More redirects than `followRedirects`, or one to a URL that is not of HTTP |
| `ERR_SSE_TYPE` | `TypeError` | An answer to `sseClient` that has no events |
| `ERR_WS_ARGUMENT` | `NetError`, `RangeError` | A code or a reason that the end of a WebSocket cannot have, or a ping that is too long |
| `ERR_WS_CLOSED` | `NetError` | A message to a WebSocket that this side ended |
| `ERR_WS_HANDSHAKE` | `NetError` | The server did not start the WebSocket |
| `ERR_HTTP_PROXY` | `NetError` | A proxy did not open the tunnel to the server |
| `ERR_HTTP_STATUS` | `RangeError` | A status of an `HttpError` that is not one of an error |
| `ERR_INDEX_RANGE` | `RangeError` | Index outside an array, a collection or a buffer, or a negative capacity |
| `ERR_INTL_VALUE` | `RangeError`, `TypeError` | Locale, option or value that a constructor of `Intl` or one of its members does not take |
| `ERR_INT_RANGE` | `RangeError` | Value outside the range of an integer type |
| `ERR_INVALID_ARG_TYPE` | `TypeError` | A chunk of a stream that is not of the type it takes |
| `ERR_INVALID_ARG_VALUE` | `RangeError`, `TypeError` | A value that a web interface does not take, as the size of a chunk or a compression format |
| `ERR_INVALID_FILE_URL_HOST` | `TypeError` | `file:` URL with a host |
| `ERR_INVALID_FILE_URL_PATH` | `TypeError` | `file:` URL with an escaped slash in its path |
| `ERR_INVALID_IP_ADDRESS` | `TypeError` | Text that is no IP address or no block of them |
| `ERR_INVALID_PATH` | `TypeError` | Path that is empty or has a NUL byte, or one of `revalidatePath` that does not start with one `/` |
| `ERR_INVALID_STATE` | `TypeError` | An operation that the state of a stream does not let, or a collection that changes while it calls a function of the program |
| `ERR_INVALID_URL` | `TypeError` | Text that is no URL |
| `ERR_INVALID_URL_PATTERN` | `TypeError` | `URLPattern` with text that is no pattern, or with a base URL apart from the parts |
| `ERR_INVALID_URL_SCHEME` | `TypeError` | URL of another scheme where a `file:` URL is needed |
| `ERR_JOB_LEADER` | `RangeError` | `jobs.leader` with a backend that the program does not have |
| `ERR_JOB_NAME` | `RangeError` | Name of a job that is wrong or that another job has |
| `ERR_JSON_BIGINT` | `TypeError` | `JSON.stringify` of a value with a `bigint` |
| `ERR_JSON_CODEC` | `TypeError` | A codec whose `rename` or `case` gives two fields the same name |
| `ERR_JSON_CYCLE` | `TypeError` | `JSON.stringify` of a value that holds itself |
| `ERR_JSON_DEPTH` | `SyntaxError` | JSON nested deeper than 512 levels |
| `ERR_JSON_NO_TEXT` | `TypeError` | `JSON.stringify` of `undefined`, a function or a value whose `toJSON` gives one (JD-048) |
| `ERR_JSON_SYNTAX` | `SyntaxError` | Text that is not JSON |
| `ERR_JSON_UNION` | `SyntaxError` | JSON that a union inside its own members reads too many times, since no property tells them apart |
| `ERR_JSON_UTF8` | `SyntaxError` | Invalid UTF-8 in JSON bytes |
| `ERR_JWKS_UNAVAILABLE` | `JwksError` | JSON Web Key Set unreachable past its cache |
| `ERR_JWT_ALGORITHM` | `JwtError` | Algorithm of a token refused, or of another key |
| `ERR_JWT_CLAIM` | `JwtError` | Claim of a token of another type or value |
| `ERR_JWT_EXPIRED` | `JwtError` | Token past its `exp` |
| `ERR_JWT_MALFORMED` | `JwtError` | Text that is no JSON Web Token |
| `ERR_JWT_NOT_YET_VALID` | `JwtError` | Token before its `nbf` |
| `ERR_JWT_SIGNATURE` | `JwtError` | Token that no key signed |
| `ERR_METRIC` | `TypeError` | A metric with a wrong name, labels or buckets, or used with labels that it does not declare |
| `ERR_LOG_LEVEL` | `TypeError` | A text of levels, of `RT_LOG` or of `configureLog`, with a word that is no level |
| `ERR_LOG_OUTPUT` | `Error` | A file of the log that does not open |
| `ERR_OAUTH_DENIED` | `OAuthError` | Sign-in that the person or the provider did not allow |
| `ERR_OAUTH_ID_TOKEN` | `OAuthError` | Sign-in without an ID token, or with one of another sign-in |
| `ERR_OAUTH_PROVIDER` | `OAuthError` | Request that the provider refused, or answer that is not one of OAuth |
| `ERR_OAUTH_STATE` | `OAuthError` | Return of a sign-in that did not start in this browser |
| `ERR_PASSKEY_BROWSER` | `PasskeyError` | Use of `passkey.client` where there are no passkeys: on the server or in a browser without them |
| `ERR_PASSKEY_CEREMONY` | `PasskeyError` | Answer of a passkey that nobody waits for, of another site or page, or without the person |
| `ERR_PASSKEY_COUNTER` | `PasskeyError` | Passkey whose count of signatures does not go on |
| `ERR_PASSKEY_ORIGIN` | `PasskeyError` | `passkey.server` without an origin of HTTPS or `localhost`, or with an `rpId` that the origin is not in |
| `ERR_PASSKEY_RESPONSE` | `PasskeyError` | Answer of a passkey that is not well formed, or of an algorithm that there is not |
| `ERR_PASSKEY_SIGNATURE` | `PasskeyError` | Answer of a passkey that its key did not sign |
| `ERR_PASSKEY_STORE` | `PasskeyError` | Answer of a passkey to a question that is in the memory of another process |
| `ERR_SESSION_TOO_LARGE` | `SessionError` | Session that does not fit in a cookie |
| `ERR_MIGRATION` | `SqlError` | The files of the migrations are not the ones that were applied, or have no order |
| `ERR_MIGRATION_CHANGED` | `SqlError` | An applied migration file changed |
| `ERR_NATIVE` | `Error` | A job of a native function that the pool of threads refused |
| `ERR_NATIVE_PANIC` | `Error` | A Rust panic inside an exported native function |
| `ERR_NO_REQUEST` | `TypeError` | A page that is made for no request, with `prerender` or `revalidate`, reads something of one, as `ctx.cookies` |
| `ERR_NOT_CLONEABLE` | `TypeError` | `structuredClone` of a value that is not serializable |
| `ERR_NOT_COMPTIME` | `Error` | A function of `rt:comptime` called outside a build |
| `ERR_NOT_SENDABLE` | `TypeError` | Something for another core has no copy and its type did not say so, as a function that is the `cause` of an error; so does an argument or a result of a cached function |
| `ERR_NOT_INTERACTIVE` | `Error` | Prompt without a terminal |
| `ERR_NATS_CLOSED` | `NatsError` | The client is closed |
| `ERR_NATS_CONFIG` | `NatsError` | A server, a name, a key of a bucket or an option that the client cannot use |
| `ERR_NATS_FULL` | `NatsError` | Too many bytes wait for a connection, or for a server that is slow to read them |
| `ERR_NATS_HEADER` | `NatsError` | A header with a line break, or a colon in its name |
| `ERR_NATS_JETSTREAM` | `NatsError` | JetStream refused the request, or a consumer gives no more messages |
| `ERR_NATS_NO_REPLY` | `NatsError` | `respond` to a message that says no subject for a reply |
| `ERR_NATS_NO_RESPONDERS` | `NatsError` | Nobody hears the subject of a request, or no stream has the one of a message |
| `ERR_NATS_PAYLOAD` | `NatsError` | A message longer than the server takes |
| `ERR_NATS_PROTOCOL` | `NatsError` | Bytes of the server that are not of NATS |
| `ERR_NATS_SERVER` | `NatsError` | The server refused the login, a message or a subscription, or closed the connection, with its reason |
| `ERR_NATS_SLOW_SUBSCRIBER` | `NatsError` | A subscriber left 64 MiB of messages without reading |
| `ERR_NATS_SUBJECT` | `NatsError` | A subject with an empty part, a space, or a wildcard where there are none |
| `ERR_NOT_RESIZABLE` | `TypeError` | `resize` of an `ArrayBuffer` without `maxByteLength` |
| `ERR_NUM_PARSE` | `SyntaxError` | String is not a number of the requested type |
| `ERR_OUT_OF_MEMORY` | `RangeError` | The core cannot allocate within its limit |
| `ERR_OUT_OF_RANGE` | `RangeError` | A number outside what a web interface takes, as the time of `AbortSignal.timeout` |
| `ERR_PERMITS` | `RangeError` | A semaphore without permits, or a request for a number of permits that it never has |
| `ERR_REDIRECT_HOST` | `TypeError` | Redirect to another host that the program has not allowed |
| `ERR_REDIS_CLOSED` | `RedisError` | The client is closed |
| `ERR_REDIS_COMMAND` | `RedisError` | A command that changes the connection, as `SELECT`, `SUBSCRIBE` or `CLIENT REPLY`, which other commands share |
| `ERR_REDIS_CONFIG` | `RedisError` | A URL or options that `redis.connect` or a command cannot use |
| `ERR_REDIS_NO_MASTER` | `RedisError` | No Sentinel gives a master, or no node of the cluster has the slot of a key |
| `ERR_REDIS_PROTOCOL` | `RedisError` | Bytes of the server that are not of RESP3, or a reply of another command |
| `ERR_REDIS_REPLY` | `RedisError` | The server refused the command or the login; `serverMessage` has its answer |
| `ERR_REDIS_SLOW_SUBSCRIBER` | `RedisError` | A subscriber left 64 MiB of messages without reading |
| `ERR_REGEX_STEPS` | `RangeError` | Regular expression exceeded its step limit |
| `ERR_REGEX_SYNTAX` | `SyntaxError` | Invalid regular expression |
| `ERR_IMAGE_INPUT` | `StorageError` | Bytes that are not an image that rt reads, or a JPEG of more than 100 scans |
| `ERR_IMAGE_OPTIONS` | `StorageError` | A side below 1, or a quality out of 1 to 100 |
| `ERR_IMAGE_TOO_LARGE` | `StorageError` | An image of more than 100 megapixels, or a side of more than 65,535 pixels or that its format does not have |
| `ERR_MAIL_ADDRESS` | `MailError` | A text that is not an address of mail |
| `ERR_MAIL_CONFIG` | `MailError` | A port, a DKIM key or another option that `mail.smtp` cannot use |
| `ERR_MAIL_MESSAGE` | `MailError` | A message without recipients, or with a wrong header or file |
| `ERR_ROUTE_DUPLICATE` | `TypeError` | Two routes of `router` for the same paths |
| `ERR_ROUTE_PATTERN` | `TypeError` | A text given to `route` that is not the pattern of a route |
| `ERR_SERVE_OPTIONS` | `TypeError` | An option of `serve` that is wrong: a limit, the address or a block of addresses |
| `ERR_SMTP_LOGIN` | `MailError` | The SMTP server has no way to log in that fits the options |
| `ERR_SMTP_PROTOCOL` | `MailError` | Bytes of the server that are not of SMTP |
| `ERR_SMTP_REFUSED` | `MailError` | The SMTP server refused the message, the login or the connection; `status` has its answer |
| `ERR_SMTP_TLS_REQUIRED` | `MailError` | SMTP server without TLS while TLS is required |
| `ERR_SOCKET_BAD_PORT` | `RangeError` | A port that is not between 0 and 65535 |
| `ERR_SQL_CLOSED` | `SqlError` | The database, the connection or the transaction ended |
| `ERR_SQL_CONNECTION` | `SqlError` | Database connection lost |
| `ERR_SQL_DATABASE` | `SqlError` | `rt.toml` has no database with the name, or the database is of another kind |
| `ERR_SQL_DECODE` | `SqlError` | A column does not decode into the row type |
| `ERR_SQL_IDENTIFIER` | `SqlError` | `sql.id` got a text that is no name |
| `ERR_SQL_NO_ROWS` | `SqlError` | `one()` found no row |
| `ERR_SQL_PARAMETER` | `SqlError` | A value that the database does not keep, or more parameters than it takes |
| `ERR_SQL_QUERY` | `SqlError` | The database refused the query |
| `ERR_SQL_TOO_MANY_ROWS` | `SqlError` | `one()` found several rows |
| `ERR_STORAGE_CALL` | `Error` | A change of an image that its thread did not end |
| `ERR_STORAGE_CLOSED` | `Error` | A bucket, an upload or an object that is not open, as one that ended |
| `ERR_STORAGE_CONFIG` | `Error` | The options of a bucket have no sense, or half a key |
| `ERR_STORAGE_CREDENTIALS` | `Error` | Nobody gives the keys of a bucket, or who should give them does not |
| `ERR_STORAGE_DENIED` | `Error` | The storage does not let those keys do that |
| `ERR_STORAGE_FILE` | `Error` | The disk of a local bucket failed |
| `ERR_STORAGE_KEY` | `Error` | A key that is empty, too long or has `.` or `..` between its slashes |
| `ERR_STORAGE_NETWORK` | `Error` | The storage did not answer after four attempts |
| `ERR_STORAGE_NOT_FOUND` | `Error` | There is no such bucket, or no object to copy |
| `ERR_STORAGE_OPTIONS` | `Error` | A range, a time, a header or a size that is not right |
| `ERR_STORAGE_SERVER` | `Error` | The storage answered with another error |
| `ERR_STORAGE_SIGNATURE` | `Error` | A signed address of a local bucket is not right or its time is over |
| `ERR_TELEMETRY` | `TypeError` | A setting of the traces or of the reports of errors that cannot be used, by its name: the endpoint, the protocol, the sampler, a list or a time |
| `ERR_TEMPLATE` | `SyntaxError` | Template of `Template.compile` that is malformed |
| `ERR_TEST_BROWSER` | `Error` | a browser does not start, ends or cannot do what a test asks |
| `ERR_TEST_SERVER` | `Error` | `testServer` cannot open the application, or its server is closed |
| `ERR_TEST_SKIP` | `Error` | A test tried to skip itself |
| `ERR_TIMEOUT` | `TimeoutError` | A timeout elapsed |
| `ERR_TIME_PARSE` | `SyntaxError` | Text that is not a date, a time or a duration in the format asked |
| `ERR_TIME_RANGE` | `RangeError` | Date or time that the calendar does not have, or an instant or a duration beyond the supported range |
| `ERR_TLS_CERT` | `NetError` | Certificate validation failed |
| `ERR_TLS_CONFIG` | `NetError` | A certificate, key or CRL cannot be read, or the options are refused |
| `ERR_TLS_HANDSHAKE` | `NetError` | TLS handshake failed |
| `ERR_TLS_KEY_LIMIT` | `NetError` | The key of a TLS 1.2 connection cannot protect more data |
| `ERR_TZ_GAP` | `RangeError` | Local time that the clocks of the zone jump over or show twice, with `reject` |
| `ERR_TZ_UNKNOWN` | `RangeError` | Unknown time zone identifier |
| `ERR_UI_CONTEXT` | `Error` | A component that asks for what is around it after its first `await`, or that nobody renders |
| `ERR_UNEXPECTED_END` | `RangeError` | Read past the end of a buffer |
| `ERR_UNKNOWN_REFINEMENT` | `Error` | Validation of a type whose `Custom` refinement nobody has declared |
| `ERR_UNWRAP` | `TypeError` | `unwrap` on an error or `none` |
| `ERR_UPDATE_TAG_CONTEXT` | `Error` | `updateTag` outside a server action |
| `ERR_MSGPACK` | `SyntaxError` | Bytes that are not one value of MessagePack |
| `ERR_MSGPACK_VALUE` | `TypeError` | A value that has no form in MessagePack |
| `ERR_PROTOBUF` | `SyntaxError` | Bytes that are not a message of Protocol Buffers |
| `ERR_PROTOBUF_VALUE` | `TypeError` | A value that its field of Protocol Buffers does not hold |
| `ERR_UTF16` | `SyntaxError` | Bytes that are not of whole UTF-16 units |
| `ERR_VALIDATION` | `Error` | A value is not of the type that `validate` was asked for. The `FnError` for the input of a server function has this code too |
| `ERR_VIEW_MUTATED` | `TypeError` | A buffer was written after `Bytes.view` (development builds), or resized or transferred (every build) |
