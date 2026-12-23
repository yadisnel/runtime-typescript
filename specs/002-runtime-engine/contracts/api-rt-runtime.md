# Contract: the `rt-runtime` crate

The Rust API that the standard library crates and the executables built by `rt build` use to start and drive the
runtime. Every function documented here has tests in `crates/rt-runtime/tests/`.

### `Runtime::builder`

```rust
pub fn builder() -> Builder;
```

Returns a builder with the defaults of the data model.

### `Builder::cores`

```rust
pub fn cores(self, n: u32) -> Self;
```

Sets the core count; `0` means the default. Values above the affinity mask size are capped and logged.

### `Builder::pin`

```rust
pub fn pin(self, on: bool) -> Self;
```

Turns CPU pinning on or off.

### `Builder::memory_per_core`

```rust
pub fn memory_per_core(self, bytes: u64) -> Self;
```

Sets the memory each core's allocator may use.

### `Builder::reactor_backend`

```rust
pub fn reactor_backend(self, backend: Backend) -> Self;
```

Forces `Backend::IoUring`, `Backend::Epoll` or `Backend::LinuxAio`.

### `Builder::blocking`

```rust
pub fn blocking(self, threads: u32, queue_per_core: u32) -> Self;
```

Sizes the blocking pool: `threads` threads (default `max(4, 2 × cores)`) and up to `queue_per_core` calls queued or
running per core (default 1024).

### `Builder::task_quota`

```rust
pub fn task_quota(self, quota: Duration) -> Self;
```

Sets the time after which `need_preempt` turns true.

### `Builder::stall_threshold`

```rust
pub fn stall_threshold(self, threshold: Duration) -> Self;
```

Sets the time a task may hold its core before the stall detector logs its stack (default 50 ms, `server.stall_threshold`).

### `Builder::build`

```rust
pub fn build(self) -> Result<Runtime, StartError>;
```

Validates the configuration and resolves the core count. Errors: `StartError::NoCpus`, `StartError::Memory`, and
`StartError::Environment` for an invalid `RT_CORES` or a file of the machine that cannot be read, `StartError::Backend` for
an invalid `RT_REACTOR`, and `StartError::Activation` for socket activation variables or descriptors that cannot be
used. Before it reads the machine it takes the listening sockets of systemd's socket activation, when `LISTEN_PID` names
this process, and keeps them by their `LISTEN_FDNAMES` names for `listen`.

### `Runtime::run`

```rust
pub fn run<F, Fut>(self, main: F) -> i32
where F: Fn(CoreId) -> Fut + Send + Sync + 'static, Fut: Future<Output = i32> + 'static;
```

Starts one thread per core, runs `main` on each, and returns the exit code: 0 when every core returns 0, otherwise the
first non-zero code. A program without the engine's allocator gets 70 and one whose blocking pool cannot start gets 71
(`EX_OSERR`); no core starts then. Core threads other than core 0 are named `rt-core-N`; core 0 is the process's main
thread and keeps the program's name.

### `core_id`

```rust
pub fn core_id() -> CoreId;
```

The current core; panics outside a core thread.

### `core_count`

```rust
pub fn core_count() -> u32;
```

The number of cores of the running runtime.

### `submit_to`

```rust
pub fn submit_to<T: Send + 'static>(core: CoreId, f: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = T>;
```

Runs `f` on `core` and returns its result on the calling core, through the engine's `smp` queues. It panics outside a core
thread, for a core the runtime does not have, and when the runtime stops before `core` answers; on a core, that panic
ends the process (FR-022).

### `spawn_blocking`

```rust
pub fn spawn_blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = Result<T, BlockingError>>;
```

Runs `f` on a thread of the blocking pool and completes on the calling core. The future gives
`BlockingError::Panicked(message)` when `f` panics, `BlockingError::QueueFull` at once when the core already has its
`queue_per_core` calls queued or running, and `BlockingError::Stopped` when the runtime stops before `f` returns.
Called outside a core thread, it panics.

### `BlockingError`

```rust
pub enum BlockingError { Panicked(String), QueueFull, Stopped }
```

Why a blocking call has no result; it implements `Display` and `std::error::Error`.

### `listen`

```rust
pub fn listen(addr: SocketAddr, options: ListenOptions) -> Result<Listener, io::Error>;
```

Opens or takes (handover, socket activation) the listening socket of the current core.

### `ListenOptions`

```rust
pub struct ListenOptions { pub backlog: u32, pub steer: Steer, pub name: Option<String> }
pub enum Steer { Cpu, Hash }
```

The backlog (default 4096), how connections reach the cores (default `Steer::Cpu`, FR-011), and the listener's name
for handover and `LISTEN_FDNAMES` (default: the address as text).

### `Listener::accept`

```rust
pub async fn accept(&self) -> io::Result<(TcpStream, SocketAddr)>;
```

Accepts the next connection of this core, with `TCP_NODELAY` on.

### `TcpStream::read`

```rust
pub async fn read(&mut self) -> io::Result<Vec<u8>>;
```

The next bytes the peer sent; empty once the peer closed its side.

### `TcpStream::split`

```rust
pub fn split(&mut self) -> (Reader<'_>, Writer<'_>, Stopper);
```

The two directions of the connection, which one task may use at the same time, and what stops them.

### `Reader::read`

```rust
pub async fn read(&mut self) -> io::Result<Vec<u8>>;
```

As `TcpStream::read`.

### `Writer::write_all`

```rust
pub async fn write_all(&mut self, bytes: &[u8]) -> io::Result<()>;
```

As `TcpStream::write_all`.

### `Stopper::stop_reading`

```rust
pub fn stop_reading(&self);
```

The connection reads no more: the read that waits and the ones after it give nothing or fail.

### `Stopper::stop_writing`

```rust
pub fn stop_writing(&self);
```

The connection writes no more: the write that waits and the ones after it fail.

### `Alarm::set`

```rust
pub fn set(&mut self, limit: Duration);
```

Makes the alarm ring after `limit`; the time it had before is forgotten. An alarm belongs to its core, and dropping it cancels
it.

### `Alarm::poll_rung`

```rust
pub fn poll_rung(&mut self, context: &mut Context<'_>) -> Poll<()>;
```

Ready once, after the alarm rings.

### `TcpStream::write_all`

```rust
pub async fn write_all(&mut self, bytes: &[u8]) -> io::Result<()>;
```

Writes and flushes `bytes`.

### `TcpStream::nodelay`

```rust
pub fn nodelay(&self) -> io::Result<bool>;
```

Whether `TCP_NODELAY` is on.

### `TcpStream::close`

```rust
pub async fn close(&mut self) -> io::Result<()>;
```

Flushes and closes the output, then the input.

### `handover_listen`

```rust
pub fn handover_listen(path: &Path) -> io::Result<HandoverServer>;
```

Serves this process's listeners to a successor.

### `handover_take`

```rust
pub fn handover_take(path: &Path) -> io::Result<Vec<Entry>>;
```

Takes the listeners of a predecessor and answers it; returns their names and addresses. The descriptors wait in the
runtime until `listen` takes them: core `k` takes the `k`-th descriptor of its listener, and the last core closes the
ones no core took.

### `sendfile`

```rust
pub async fn sendfile(socket: &mut TcpStream, file: &File, offset: u64, len: u64) -> io::Result<u64>;
```

Sends `len` bytes of `file` from `offset`, after the bytes already written to the stream, and returns the bytes sent:
fewer than `len` when the file ends first. The engine's `ConnectedSocket::sendfile` does the sending.

### `need_preempt`

```rust
pub fn need_preempt() -> bool;
```

True when the current task has used its quota; false again once it yields. Compiled code reads the same flag through
the C symbol `rt_need_preempt`, which `rt-engine` defines (D-057).

### `on_core_start`

```rust
pub fn on_core_start(hook: fn(CoreId));
```

Registers a hook run on each core before `main`.

### `on_core_stop`

```rust
pub fn on_core_stop(hook: fn(CoreId));
```

Registers a hook run on each core after `main` returns.

### `on_task_end`

```rust
pub fn on_task_end(hook: fn());
```

Registers a hook run on the task's core after each task started with `spawn` ends, by returning or by being dropped
unfinished (finalizers, 011).

### `spawn`

```rust
pub fn spawn(task: impl Future<Output = ()> + 'static);
```

Starts `task` as a top-level task of the current core without waiting for it; the `on_task_end` hooks run when it ends.
Called outside a core thread, it panics.

### `on_idle`

```rust
pub fn on_idle(hook: fn() -> bool);
```

Registers a hook run when the core is idle; returning true means more idle work remains (incremental collection), and
the core calls the idle hooks again instead of sleeping. The cores read the hooks when they start: every hook is
registered before `Runtime::run`, and registering one while the runtime runs panics.

### `signals::on_shutdown`

```rust
pub fn on_shutdown(hook: fn());
```

Registers the hook started on every core by the first `SIGTERM` or `SIGINT`.

### `signals::on_reload`

```rust
pub fn on_reload(hook: fn());
```

Registers the hook run on `SIGHUP`.

### `use_engine_allocator`

```rust
macro_rules! use_engine_allocator { () => { /* #[global_allocator] static … */ } }
```

Installs the engine's per-core allocator in an executable.
