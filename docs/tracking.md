# Code tracking

Each work cycle adds a section with its date. The section lists the tasks closed with their specification and task ids,
the tests added with their result, the coverage measured per crate and per `std/` module, and each defect found with
its fix. Sections are ordered from the newest cycle to the oldest. The cycles of earlier days are in
[docs/tracking/](tracking/), one file per day. Those of the compiler of 22-12-2026 have
[their own](tracking/2026-12-22-compiler.md).

## 22-12-2026: promises (019)

`std/lang/promise.ts` has the members of `Promise` and its constructor. Two programs of `crates/rtc-tests/std` run them.
`promise-members` prints what Node prints, with its microtasks in the same order. `promise-reasons` covers JD-004.
T022 is open because `Promise.any` makes an `AggregateError`, whose constructor takes an array as an `Iterable`, and the
lowering has no such conversion yet.

The checker has the official signatures of `Promise.all` and `Promise.allSettled`, so it now has mapped types over arrays
and tuples (`crates/rtc-types/src/mapped_types.rs`). The lowering takes rest parameters whose type is a tuple.

Three defects found on the way and fixed. An object type matched the shape of another one whose function takes fewer types of
arguments, as `Pair<string>` did for `Pair<number>`. A promise that is never fulfilled, returned by an `async` function,
did not compile. The verifier refused a literal of a list or an object with an `await` inside, because its values were
stored without the barrier of the collector.

## 22-12-2026: functions that wait (009)

| Item | Result |
| --- | --- |
| Closed tasks | 009 T014. T013 and T015 wait for the library of `Promise` (019 T022), whose `then` they order |
| Tests | Four programs of the corpus and their output in Node, in the interpreter and as native code on arm64; the pass on IR written by hand; a promise awaited from Rust |
| Not checked | The start of an executable whose entry module waits, which needs Linux; x86-64; coverage |

### Defects found and fixed in the cycle

- A promise was allocated beside the state of its function. A promise that outlived the task pointed into an arena that
  had ended. The analysis of 008 decides each place now.
- A microtask ran in whichever arena was current. It runs in that of its state, or not at all when it has ended.
- `return p` inside a `try` took the error of `p` as caught.
- The test of the layouts and that of the licenses expected what the program gave before the allocations followed the
  analysis and before it linked `rt-cldr` and `rt-regex`.

## 22-12-2026: SQLite inside (036)

| Item | Result |
| --- | --- |
| Closed tasks | none. 036 T001 is written and still needs its run on Linux with musl. The Rust part of T008 is done |
| Tests | `rt-sqlite`, 10, and `rt-std-sql`, 80, green on macOS |
| Not checked | Coverage and Linux with musl |

The amalgamation has the SHA3-256 of the download page. The 36 declarations were compared with `sqlite3.h`, and the tests
detect 15 changes made on purpose.

A test with eight threads that open the same new file found that SQLite answers `database is locked` without a wait when
two connections change a file to WAL. `sqlite::open` tries again until `busyTimeout` ends.

From `55838ff7` on, `cargo xtask check-pinned` failed: 036, 050 and 051 had started without their service images, which are
in `e2e/compose.yaml` now. Nobody has started the three databases yet.

## 22-12-2026: the protocols of PostgreSQL and MySQL (036)

| Item | Result |
| --- | --- |
| Closed tasks | 036 T011. The Rust part of T006, T007 and T010 is done; `std/postgres/`, `std/mysql/` and the fields that the compiler writes are not |
| Tests | `rt-std-sql`, 70, green on macOS |
| Not checked | Coverage, Miri, Linux and any real server (036 T003) |

The exchange of SCRAM-SHA-256 is that of RFC 7677, and the proofs of MySQL are those of the tests of
`go-sql-driver/mysql`. The bytes of `numeric` come from a second program, written in Python from the layout of
`numeric_send`. The tests detect 101 changes made on purpose, 13 of them after a new case. The targets `pg_backend_messages` and `mysql_packets` ran for 46 seconds each.

Two defects of the new code came out before its first commit. A list of PostgreSQL with no dimensions and bytes after them
was read as its first element. The fuzzer found that a row that came before `BindComplete` was given before the columns of
its query, with the input that is now in `fuzz/regressions/pg_backend_messages/`.

## 22-12-2026: messages, SMTP and S3 (050, 051)

| Item | Result |
| --- | --- |
| Closed tasks | 050 T003, 051 T005. The Rust part of 050 T002 and 051 T003 is done; the sockets, `std/mail/` and `std/storage/` are not |
| Tests | `rt-std-mail`, 27, and `rt-std-storage`, 29, green on macOS |
| Not checked | Coverage, Miri, Linux, Mailpit (050 T001) and MinIO (051 T001) |

A signature of DKIM is byte by byte that of RFC 8463 with both keys, and those of S3 are the six examples of its
reference, the form among them. The tests detect 61 changes made on purpose, 11 of them after a new case. The
targets `smtp_replies` and `s3_answers` ran for 46 seconds each without a failure.

The contract of `presignPut` had a `maxSize` that the signature of S3 cannot give. It is `size` now. The
limit is in `presignPost`.

## 22-12-2026: the protocol of NATS (037)

| Item | Result |
| --- | --- |
| Closed tasks | None. The Rust part of T009 and T010 is done; the sockets and `std/nats/` are not |
| Tests | `rt-std-nats`, 27, green on macOS |
| Not checked | Coverage, Miri, Linux and any server of NATS |

The messages and the pair of keys of the tests are those of the documentation of NATS. The subject of a new consumer with
a filter and the error 10037 of a key without a value have no source in the tests, so a server has to confirm them. The
tests detect 24 changes made on purpose, one of them after a new case. The new target `nats_protocol` ran for 46 seconds
and 2,020,169 inputs without a failure.

## 22-12-2026: the protocol of Redis (037)

| Item | Result |
| --- | --- |
| Closed tasks | None. The Rust part of T011 and T012, and the RESP3 of T003 to T006, are done; the sockets and `std/redis/` are not |
| Tests | `rt-std-redis`, 24, green on macOS |
| Not checked | Coverage, Miri, Linux and any server of Redis or Valkey |

The examples of the protocol are those of its specification, and the slots are those of the documentation of Redis and
of the CRC of Python. The tests detect 23 of 25 changes made on purpose, two of them after a new test. Of the other two,
one only makes a search slower and one leaves an empty range that no slot finds. The new target `resp3` ran for 46
seconds and 903,805 inputs without a failure.

## 22-12-2026: certificates with ACME and the OCSP staple (032)

| Item | Result |
| --- | --- |
| Closed tasks | 032 T014. The protocol of T013 and the stapler of T015 are done; their connection to the server is not |
| Tests | `rt-std-net`, 38 new ones, green on macOS |
| Not checked | Coverage, Miri, Linux, Pebble (T012) and any public authority |

An authority of the tests checks the signature, the nonce, the URL and the account of each request, looks for the proof
and signs the certificate. A test makes it answer in 18 other ways, most of them failures. The tests detect 28 changes made on purpose; the limit of a long
wait had no test at first. The new target `acme_response` ran for 46 seconds and 20,628 inputs without a failure.

The contract named `zerossl` without a way to give the account of a customer that it asks for: `tls.ca_account` and
`tls.ca_account_key` are new.

## 22-12-2026: the native part of `rt:crypto` (046)

| Item | Result |
| --- | --- |
| Closed tasks | None. The Rust part of T004, T005 and T006 is done; the calls from `std/crypto/` are not |
| Tests | `rt-std-crypto`, `rt-crypto` and `rt-x509`, green on macOS |
| Not checked | Coverage, Miri, Linux, the throughput of SC-002 and the timing statistics of SC-003 on the server |

The vectors are those of Wycheproof. The files for XChaCha20-Poly1305 and for primality are new, from the same commit.
OpenSSL 4.1.0 accepts a new RSA key of each length (`openssl pkey -check`). Tests detect 19 of
20 changes made on purpose, four of them since they showed that a test was missing. The other change showed a line that
was not needed.

## 22-12-2026: the DNS resolver (032)

| Item | Result |
| --- | --- |
| Closed tasks | None. T010 is written and waits for its run on Linux; T011 waits for `tcp.connect` |
| Tests | `rt-std-net`, green on macOS; its test program `linux` only passes Clippy for x86-64 and arm64 |
| Not checked | Coverage, Miri and Linux |

A DNS server of the tests answers by UDP and TCP, sends false responses first, stays silent or fails. Ten changes made on
purpose to the resolver each fail a test, one of them by not ending; the limit of a name in a message had none at first. The attempts to connect are tested with a clock
that the test moves.

## 22-12-2026: the native part of `rt:fs` (031)

| Item | Result |
| --- | --- |
| Closed tasks | None: T007 and T008 are written and wait for their run on Linux |
| Tests | `rt-std-fs`, green on macOS; its test program `linux` only passes Clippy for x86-64 and arm64 |
| Not checked | Coverage, Miri and Linux, with `CachedFile` of the engine and the inotify of the machine |

A model of a file system with late events compared the paths that the watcher tells with the tree, over 1,999 generated
histories. It found three defects before the first commit. A folder renamed before its watch started was lost. A rename
into a folder that had just been listed gave its path twice. A folder that moved lost its content when its watch started
before the event of the move was read; the program now gets `overflow` in that case.

## 22-12-2026: base64, base32 and hexadecimal (027)

| Item | Result |
| --- | --- |
| Closed tasks | 027 T005 |
| Tests | `rt-std-encoding`, green on macOS, for arm64 and for x86-64 (SSE4.1 and AVX2, through Rosetta) |
| Not checked | Coverage, Miri and Linux |

Nine changes made on purpose to the vector and the portable code each failed a test. On the owner's Mac, with other work
on it, NEON encoded base64 at 14 GB/s and decoded it at 8 GB/s. The measurement of SC-002 is that of T009, on x86-64.

## 22-12-2026: the native part of `rt:json` (026)

| Item | Result |
| --- | --- |
| Closed tasks | 026 T005 |
| Tests | `rt-std-json`, green on macOS, for arm64 and for x86-64 (SSE2 and AVX2, through Rosetta) |
| Not checked | Coverage, Miri and Linux |

The 340 files of JSONTestSuite are in the tests. The reader and the writer gave the same as `JSON.parse` and
`JSON.stringify` of Node 24 on 60,000 generated texts, half of them damaged. On the owner's Mac, with other work on it,
the index of `twitter.json` was built at 2 to 3.5 GB/s and the whole text checked at 0.9 to 1.3 GB/s. The measurement
of SC-002 is that of T009, on x86-64.

## 22-12-2026: revoked certificates and the TLS 1.2 key limit (032)

| Item | Result |
| --- | --- |
| Closed tasks | 032 T020 |
| Tests | `rt-tls` and `rt-x509`, green on macOS |
| Not checked | Coverage, Miri and Linux |

Eleven protections of the change were removed one at a time. A test failed for each one; the time of the response in
the ticket of a resumed session had no test at first and has one now.

### Defects found and fixed in the cycle

- The fix log of `docs/origin.md` has the defects of `rt-tls` and `rt-x509`.
- The specification did not say what a client does with a certificate whose revocation nobody checked (D-071).

## 22-12-2026: habits and equivalents of other frameworks (016)

| Item | Result |
| --- | --- |
| Closed tasks | 016 T012, T013, T014 |
| Tests | `habits`, `equivalents`, `catalogue` and `commands` of `rt-cli`, `equivalents` of `rtc-diag`, `intersections` of `rtc-types`, green on macOS |
| Not checked | Coverage and Linux |

`catalogue/equivalents.toml` has 342 rows and every example compiles. The modules of `rt:` that do not exist yet are
declared in `crates/rtc-tests/std/`, which a test compares with 44 contracts.

### Defects found and fixed in the cycle

- The contracts of 16 specifications had types that 003 rejects (D-075).
- An intersection with a reference to a union took the reference for an object, so `Form` of `rt:ui` rejected its own
  children (007).
- `check-deps` took a member called `require` for the function of Node, so the declarations of `rt:config` and `rt:auth`
  failed the gate (001 FR-008).
- `text as keyof T` was TS2352, `Array.isArray` gave a union with readonly arrays the members that are no arrays, and an
  alias with a template literal type over its parameters was read once, as `string`, instead of at each use (007).


## 22-12-2026: time zones and cron schedules (028, 044)

| Item | Result |
| --- | --- |
| Closed tasks | 028 T002, 044 T021 |
| Tests | `rt-tz`, `rt-tzgen` and `rt-cron`, green on macOS |
| Not checked | Coverage, Miri and Linux |

`rt-tz` has the 598 names of the release 2026f of the IANA database. Outside the repository it was compared with the
`zdump` of that release: 395,022 instants from 1800 to 2450 without a difference. The tests of `rt-cron` compare
generated schedules with their definition, minute by minute, on seven nights when a clock changes.

### Defects found and fixed in the cycle

- The fix log of `docs/origin.md` has the defects of the three sources.

## 22-12-2026: BLAKE3, Argon2id and random bytes (046)

| Item | Result |
| --- | --- |
| Closed tasks | 046 T001 |
| Tests | `rt-blake3`, `rt-argon2` and `rt-random`, green on macOS |
| Not checked | Coverage, Miri and Linux; the SSE4.1 and AVX2 code on a real processor |

`rt-blake3` is compared with the reference implementation of its authors and with the official vectors, on the portable
path and on NEON. The SSE4.1 and AVX2 code compiles for Linux and gave the same hashes on the arm64 Mac with its
instructions emulated in Rust, outside the repository. `rt-argon2` gives the vector of RFC 9106 and the keys that
OpenSSL 4.1.0 derives in 80 cases.

### Defects found and fixed in the cycle

- `rt-random` and the engine read `/dev/urandom`, which a container may lack (fix log of `docs/origin.md`).

## 22-12-2026: TLS, certificates and roots (032)

| Item | Result |
| --- | --- |
| Closed tasks | 032 T001 |
| Tests | `rt-crypto`, `rt-x509`, `rt-tls`, `rt-roots` and `cargo xtask roots`, green on macOS |
| Not checked | Coverage, Miri and Linux |

Besides the official vectors, `rt-x509` was compared with `openssl verify` on 10,445 random chains, and `rt-tls` with
OpenSSL 3.6.3 in 92 handshakes, as client and as server. The 112 roots are those of the file that curl publishes, which
has one more, trusted only for email. With them `rt-tls` read the answers of nine public servers and refused the expired,
self-signed and misnamed certificates of badssl.com.

### Defects found and fixed in the cycle

- The fix log of `docs/origin.md` has the defects of the three copied crates; all of them exist in TeselaDB.

## 22-12-2026: copied and imported libraries (021, 027, 033)

| Item | Result |
| --- | --- |
| Closed tasks | 021 T001, 027 T001, 033 T001 |
| Tests | `rt-hash`, `rt-deflate`, `rt-brotli`, `rt-encoding-core`, `rt-compress` and `rt-http-proto`, green on macOS |
| Not checked | Coverage, Miri and Linux |

The decoders were compared with another implementation on generated and damaged data: `rt-brotli` with the original
`brotli` and with the C library of Node, `rt-encoding-core` with Python, and `rt-compress` with the C library of
Zstandard 1.5.7. `rt-http-proto` passes the 147 cases of h2spec 2.6.0 (built from its source for macOS, against a test
server outside the repository) and exchanged 7,000 messages with the clients of Node.

### Defects found and fixed in the cycle

- The fix log of `docs/origin.md` has one row for each defective file of the sources.
- `cargo xtask check-deps` took any path with the letters `std::fs` for a use of files, such as `zstd::fse`.
