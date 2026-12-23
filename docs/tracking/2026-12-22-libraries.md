# Code tracking: the libraries, 22-12-2026

The first cycles of that day on the native parts of `std/` and on the diagnostics, from the newest to the oldest. The
others are in [docs/tracking.md](../tracking.md).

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
