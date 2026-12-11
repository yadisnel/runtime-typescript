# Glossary

The same concept always has the same name in the specifications, the code and the documentation. Terms are sorted
alphabetically.

| Term | Meaning |
| --- | --- |
| Action | A server function declared with `action(fn)`: a POST that also works as a plain HTML form without JavaScript. |
| AOT | Ahead-of-time compilation: all code is compiled before it runs. rt has no JIT and no interpreter. |
| Arena | A region of memory of one request; everything allocated in it is freed at once when the response ends. |
| Asset | A file the application imports (image, CSS, font) that the build hashes and optimizes; the executable serves it. |
| Blocking pool | The threads outside the cores where blocking work runs (`blocking` functions, SQLite, image transforms). |
| Comptime | Code run during the build whose result is stored as a constant in the executable. |
| Core | One CPU with its pinned thread; the thread owns its reactor, its heap, its collector, its arenas, its timers and its pools. In the engine code it is called a shard. |
| Ctx | The typed, extensible request context handlers and middleware receive. |
| Diagnostic | A compiler message with a stable code, a span, a reason and, for strict-mode rejections, a suggested rewrite. |
| Engine | `crates/rt-engine`, the runtime copied from TeselaDB's engine (D-005). |
| Escape analysis | Deciding whether a value can outlive the function or request that creates it. |
| Executable | The single static ELF file `rt build` produces. |
| Handover | Passing listening sockets from an old process to a new one with `SCM_RIGHTS` (D-022). |
| Hydration | Connecting island JavaScript to the HTML the server already rendered, without recreating the DOM. |
| IR | rt's typed intermediate representation, shared by Cranelift, LLVM and the island emitter. |
| Island | A component wrapped in `island()`: the only kind of component that sends JavaScript to the browser. |
| Loader | The function a `.tsx` route exports to fetch the data of its page. |
| Monomorphization | Generating one specialized copy of a generic function for each concrete type. |
| Query | A server function declared with `query(fn)`: a cacheable GET with an ETag. |
| Reactor | The per-core event loop that waits for I/O and advances the tasks that can continue. |
| Registry | The rt package registry (`registry/`, D-014). |
| Server function | Code in a `.server.ts` file exposed over HTTP through `query`, `action`, `stream` or `task`. |
| Shape | The fixed layout of an object type: its fields, their order and their offsets. |
| Signal | A reactive value; when it changes, only what depends on it updates. |
| SSR | Server-side rendering: producing HTML on the server, here streamed as it becomes ready. |
| Strict mode | The subset of TypeScript rt accepts (003). |
| Stream | A server function declared with `stream(fn)` that returns an `AsyncIterable`, sent over SSE or WebSocket. |
| Target | The platform of an executable: `linux-x64` or `linux-arm64`, with `musl` or `gnu`. |
| Task (server) | A server function declared with `task(fn)`: work queued on the core, with no HTTP. |
| Toolchain | The `rt` CLI with the compiler, the linker, the sysroots and the prebuilt runtime. |
| WTF-8 | UTF-8 extended to admit lone surrogates; rt's string representation (D-018). |
