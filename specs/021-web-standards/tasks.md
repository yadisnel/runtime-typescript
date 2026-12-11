# Tasks: 021 Web standards

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 0: copied and imported code (D-046)

- [ ] T001 `crates/rt-deflate` copied from `teseladb-deflate` and `crates/rt-brotli` imported from `brotli` at a pinned commit, each with its tests first and its rows in `docs/origin.md` (FR-011)

## Phase 1: conformance first
- [ ] T002 `crates/xtask/src/wpt.rs`: WPT runner with an rt `testharness` and `--select`; WPT fetched at a pinned commit; selection committed (FR-001)
- [ ] T003 [US3] `std/web/tests/`: Wycheproof vectors and interoperability fixtures with the reference engine; fail first (FR-009, SC-003)
- [ ] T004 [US2] `std/web/tests/`: streaming memory test of story 2 and the chunk timing test; fail first (FR-005, SC-002)

## Phase 2: story 1, the interfaces (P1)
- [ ] T005 [US1] `std/web/fetch.ts`: `fetch` (FR-002)
- [ ] T006 [US1] `std/web/request.ts`, `response.ts`, `headers.ts`: `Request`, `Request.prototype.method`, `Request.prototype.url`, `Request.prototype.headers`, `Request.prototype.body`, `Request.prototype.bodyUsed`, `Request.prototype.signal`, `Request.prototype.redirect`, `Request.prototype.keepalive`, `Request.prototype.arrayBuffer`, `Request.prototype.bytes`, `Request.prototype.blob`, `Request.prototype.formData`, `Request.prototype.json` (FR-003)
- [ ] T007 [US1] `std/web/request.ts`, `response.ts`, `headers.ts`: `Request.prototype.text`, `Request.prototype.clone`, `Response`, `Response.json`, `Response.redirect`, `Response.error`, `Response.prototype.status`, `Response.prototype.statusText`, `Response.prototype.ok`, `Response.prototype.headers`, `Response.prototype.body`, `Response.prototype.bodyUsed`, `Response.prototype.redirected`, `Response.prototype.type` (FR-003)
- [ ] T008 [US1] `std/web/request.ts`, `response.ts`, `headers.ts`: `Response.prototype.url`, `Response.prototype.arrayBuffer`, `Response.prototype.bytes`, `Response.prototype.blob`, `Response.prototype.formData`, `Response.prototype.json`, `Response.prototype.text`, `Response.prototype.clone`, `Headers`, `Headers.prototype.append`, `Headers.prototype.delete`, `Headers.prototype.get`, `Headers.prototype.getSetCookie`, `Headers.prototype.has` (FR-003)
- [ ] T009 [US1] `std/web/request.ts`, `response.ts`, `headers.ts`: `Headers.prototype.set`, `Headers.prototype.forEach`, `Headers.prototype.entries`, `Headers.prototype.keys`, `Headers.prototype.values` (FR-003)
- [ ] T010 [US1] `std/web/url.ts` and `crates/rt-std-web/src/url.rs`: `URL`, `URL.canParse`, `URL.parse`, `URL.prototype.href`, `URL.prototype.protocol`, `URL.prototype.username`, `URL.prototype.password`, `URL.prototype.host`, `URL.prototype.hostname`, `URL.prototype.port`, `URL.prototype.pathname`, `URL.prototype.search`, `URL.prototype.hash`, `URL.prototype.origin` (FR-004)
- [ ] T011 [US1] `std/web/url.ts` and `crates/rt-std-web/src/url.rs`: `URL.prototype.searchParams`, `URL.prototype.toString`, `URL.prototype.toJSON`, `URLSearchParams`, `URLSearchParams.prototype.append`, `URLSearchParams.prototype.delete`, `URLSearchParams.prototype.get`, `URLSearchParams.prototype.getAll`, `URLSearchParams.prototype.has`, `URLSearchParams.prototype.set`, `URLSearchParams.prototype.sort`, `URLSearchParams.prototype.size`, `URLSearchParams.prototype.toString`, `URLSearchParams.prototype.forEach` (FR-004)
- [ ] T012 [US1] `std/web/url.ts` and `crates/rt-std-web/src/url.rs`: `URLSearchParams.prototype.entries`, `URLSearchParams.prototype.keys`, `URLSearchParams.prototype.values`, `URLPattern`, `URLPattern.prototype.test`, `URLPattern.prototype.exec` (FR-004)
- [ ] T013 [US1] `std/web/streams.ts`: `ReadableStream`, `ReadableStream.from`, `ReadableStream.prototype.locked`, `ReadableStream.prototype.cancel`, `ReadableStream.prototype.getReader`, `ReadableStream.prototype.pipeThrough`, `ReadableStream.prototype.pipeTo`, `ReadableStream.prototype.tee`, `ReadableStream.prototype.values`, `ReadableStreamDefaultReader.prototype.read`, `ReadableStreamDefaultReader.prototype.releaseLock`, `ReadableStreamDefaultReader.prototype.cancel`, `ReadableStreamDefaultReader.prototype.closed`, `ReadableStreamBYOBReader.prototype.read` (FR-005)
- [ ] T014 [US1] `std/web/streams.ts`: `ReadableStreamDefaultController.prototype.enqueue`, `ReadableStreamDefaultController.prototype.close`, `ReadableStreamDefaultController.prototype.error`, `ReadableStreamDefaultController.prototype.desiredSize`, `WritableStream`, `WritableStream.prototype.locked`, `WritableStream.prototype.abort`, `WritableStream.prototype.close`, `WritableStream.prototype.getWriter`, `WritableStreamDefaultWriter.prototype.write`, `WritableStreamDefaultWriter.prototype.close`, `WritableStreamDefaultWriter.prototype.abort`, `WritableStreamDefaultWriter.prototype.releaseLock`, `WritableStreamDefaultWriter.prototype.ready` (FR-005)
- [ ] T015 [US1] `std/web/streams.ts`: `WritableStreamDefaultWriter.prototype.desiredSize`, `TransformStream`, `TransformStream.prototype.readable`, `TransformStream.prototype.writable`, `ByteLengthQueuingStrategy`, `CountQueuingStrategy`, `CompressionStream`, `DecompressionStream` (FR-005)
- [ ] T016 [US1] `std/web/encoding.ts` and `crates/rt-std-web/src/encoding.rs`: `TextEncoder`, `TextEncoder.prototype.encode`, `TextEncoder.prototype.encodeInto`, `TextDecoder`, `TextDecoder.prototype.decode`, `TextEncoderStream`, `TextDecoderStream`, `atob`, `btoa` (FR-006)
- [ ] T017 [US1] `std/web/events.ts` and `abort.ts`: `AbortController`, `AbortController.prototype.signal`, `AbortController.prototype.abort`, `AbortSignal.abort`, `AbortSignal.timeout`, `AbortSignal.any`, `AbortSignal.prototype.aborted`, `AbortSignal.prototype.reason`, `AbortSignal.prototype.throwIfAborted`, `AbortSignal.prototype.onabort`, `Event`, `Event.prototype.type`, `Event.prototype.preventDefault`, `Event.prototype.stopImmediatePropagation` (FR-007)
- [ ] T018 [US1] `std/web/events.ts` and `abort.ts`: `CustomEvent`, `CustomEvent.prototype.detail`, `EventTarget`, `EventTarget.prototype.addEventListener`, `EventTarget.prototype.removeEventListener`, `EventTarget.prototype.dispatchEvent`, `DOMException` (FR-007)
- [ ] T019 [US1] `std/web/blob.ts` and `formdata.ts`: `Blob`, `Blob.prototype.size`, `Blob.prototype.type`, `Blob.prototype.slice`, `Blob.prototype.arrayBuffer`, `Blob.prototype.bytes`, `Blob.prototype.text`, `Blob.prototype.stream`, `File`, `File.prototype.name`, `File.prototype.lastModified`, `FormData`, `FormData.prototype.append`, `FormData.prototype.delete` (FR-008)
- [ ] T020 [US1] `std/web/blob.ts` and `formdata.ts`: `FormData.prototype.get`, `FormData.prototype.getAll`, `FormData.prototype.has`, `FormData.prototype.set`, `FormData.prototype.entries`, `FormData.prototype.keys`, `FormData.prototype.values`, `FormData.prototype.forEach` (FR-008)
- [ ] T021 [US1] `std/web/crypto.ts` and `crates/rt-std-web/src/subtle.rs`: `crypto.getRandomValues`, `crypto.randomUUID`, `crypto.subtle`, `SubtleCrypto.prototype.digest`, `SubtleCrypto.prototype.importKey`, `SubtleCrypto.prototype.exportKey`, `SubtleCrypto.prototype.generateKey`, `SubtleCrypto.prototype.sign`, `SubtleCrypto.prototype.verify`, `SubtleCrypto.prototype.encrypt`, `SubtleCrypto.prototype.decrypt`, `SubtleCrypto.prototype.deriveBits`, `SubtleCrypto.prototype.deriveKey`, `SubtleCrypto.prototype.wrapKey` (FR-009)
- [ ] T022 [US1] `std/web/crypto.ts` and `crates/rt-std-web/src/subtle.rs`: `SubtleCrypto.prototype.unwrapKey`, `CryptoKey.prototype.type`, `CryptoKey.prototype.algorithm`, `CryptoKey.prototype.extractable`, `CryptoKey.prototype.usages` (FR-009)
- [ ] T023 [US1] `std/web/performance.ts`: `performance.now`, `performance.timeOrigin`, `performance.mark`, `performance.measure`, `performance.getEntriesByName`, `performance.clearMarks`, `performance.clearMeasures` (FR-010)
- [ ] T024 [US1] compression streams with `gzip`, `deflate`, `deflate-raw` and `brotli`, divergence row added to `docs/js-divergences.md` (FR-011)
- [ ] T025 [US1] island mapping of web classes to browser globals in `crates/rtc-client/src/web_globals.rs`, with a test that the island bundle references the globals and ships no implementation (FR-012)

## Fuzzing (D-054)

- [ ] T026 `fuzz/targets/url.rs`, `multipart.rs`, `text_decoder.rs`, `formdata.rs`, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 3: closing
- [ ] T027 `docs/tracking.md`: URL parsing benchmark (SC-004)
- [ ] T028 selected WPT at 100 % on both targets and builds; coverage of `std/web/` and `rt-std-web` at 95 % (SC-001)

