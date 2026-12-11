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

Sizes the blocking pool.

### `Builder::task_quota`

```rust
pub fn task_quota(self, quota: Duration) -> Self;
```

Sets the time after which `need_preempt` turns true.

### `Builder::build`

```rust
pub fn build(self) -> Result<Runtime, StartError>;
```

Validates the configuration and resolves the core count. Errors: `StartError::NoCpus`, `StartError::Memory`, and
`StartError::Environment` for an invalid `RT_CORES` or a file of the machine that cannot be read.

### `Runtime::run`

```rust
pub fn run<F, Fut>(self, main: F) -> i32
where F: Fn(CoreId) -> Fut + Send + Sync + 'static, Fut: Future<Output = i32> + 'static;
```

Starts one thread per core, runs `main` on each, and returns the exit code: 0 when every core returns 0, otherwise the
first non-zero code.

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

Runs `f` on `core` and returns its result on the calling core, through the engine's `smp` queues.

### `spawn_blocking`

```rust
pub fn spawn_blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = Result<T, BlockingError>>;
```

Runs `f` on the blocking pool; `BlockingError::Panicked` when `f` panics.

### `listen`

```rust
pub fn listen(addr: SocketAddr, options: ListenOptions) -> Result<Listener, io::Error>;
```

Opens or takes (handover, socket activation) the listening socket of the current core.

### `Listener::accept`

```rust
pub async fn accept(&self) -> io::Result<(TcpStream, SocketAddr)>;
```

Accepts the next connection of this core.

### `handover_listen`

```rust
pub fn handover_listen(path: &Path) -> io::Result<HandoverServer>;
```

Serves this process's listeners to a successor.

### `handover_take`

```rust
pub fn handover_take(path: &Path) -> io::Result<Vec<(String, OwnedFd)>>;
```

Takes the listeners of a predecessor.

### `sendfile`

```rust
pub async fn sendfile(socket: &TcpStream, file: &File, offset: u64, len: u64) -> io::Result<u64>;
```

Sends a file range; returns the bytes sent.

### `need_preempt`

```rust
#[no_mangle] pub extern "C" fn rt_need_preempt() -> bool;
```

True when the current task has used its quota.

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

Registers a hook run after each top-level task finishes (arena release, 011).

### `on_idle`

```rust
pub fn on_idle(hook: fn() -> bool);
```

Registers a hook run when the core is idle; returning true means more idle work remains (incremental collection).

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
