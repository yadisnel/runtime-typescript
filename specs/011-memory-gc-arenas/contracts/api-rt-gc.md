# Contract: the `rt-gc` crate

The Rust API the runtime and the native standard library use. Every function works on the heap of the current core.

### `Heap::init_core`

```rust
pub fn init_core(core: u32, limit_bytes: usize);
```

Creates the heap of the current core; called from `on_core_start`. It reads `RT_GC_VERIFY` and `RT_GC_STRESS`;
`init_core_with` takes the parameters instead.

### `Heap::drop_core`

```rust
pub fn drop_core();
```

Ends the heap of the current core and gives its memory back. A program that ends does not call it: its tasks may still
hold arenas.

### `Heap::set_stack`

```rust
pub unsafe fn set_stack(base: *const u8) -> *const u8;
```

Says where the stack of the running code starts and gives the previous one; called when the core starts and at each change
of stack. Until the first call only the handles and the root sources keep objects alive.

### `Heap::add_root_source`

```rust
pub fn add_root_source(source: fn(&mut Roots<'_>));
```

Adds a function that reports roots at each collection: parked stacks (`Roots::words`), module bindings and queues
(`Roots::value`, `Roots::object`). It must not call the heap.

### `Heap::alloc`

```rust
pub fn alloc(type_id: u32, size: usize) -> NonNull<u8>;
pub fn try_alloc(type_id: u32, size: usize) -> Result<NonNull<u8>, OutOfMemory>;
```

Allocates a zeroed heap object of `size` bytes, header included; may collect. Without memory after a full collection
`try_alloc` gives an error, which `rt-abi` turns into a `RangeError` or the end of the process, and `alloc` panics.

### `Heap::collect`

```rust
pub fn collect(kind: CollectKind);
```

Runs a minor or major collection now, then the finalizers of what it found dead. A mark under way ends as the major
collection it is.

### `Heap::idle_work`

```rust
pub fn idle_work(budget: Duration) -> bool;
```

Does incremental work: marking, sweeping and finalizers; true when work remains.

### `Heap::register_finalizer`

```rust
pub fn register_finalizer(object: NonNull<u8>, finalizer: fn(NonNull<u8>));
```

Runs `finalizer` once after the object is found dead.

### `Heap::weak_cell`

```rust
pub unsafe fn weak_cell(key: NonNull<u8>, value: *mut u8, notice: *mut u8) -> Result<NonNull<u8>, OutOfMemory>;
```

A weak cell (FR-011); `value` and `notice` may be null. A key in an arena panics.

### `Heap::take_notices`

```rust
pub fn take_notices() -> Vec<RootHandle>;
```

The notices of the cells whose keys the collections found dead since the last call, each one once.

### `Heap::keep_for_job`

```rust
pub fn keep_for_job(object: NonNull<u8>);
```

Keeps an object alive until `Heap::end_job`: what a job reads through a `WeakRef` stays until the job ends.

### `Heap::end_job`

```rust
pub fn end_job();
```

Forgets the objects of `Heap::keep_for_job`. The runtime calls it at the end of each task and its microtasks.

### `Heap::run_finalizers`

```rust
pub fn run_finalizers() -> usize;
```

Runs the finalizers of the objects found dead by the collections that allocations started; called from `on_task_end`.

### `Heap::root`

```rust
pub fn root(object: NonNull<u8>) -> RootHandle;
```

Keeps an object alive from native code until the handle drops.

### `Heap::stats`

```rust
pub fn stats() -> HeapStats;
```

Per-core statistics for metrics. `allocated_bytes` counts what the core took from its heap since it started. With
`RT_GC_STATS=1` an executable writes them when each core ends (FR-017).

### `use_collector`

```rust
pub fn use_collector();
```

In `rt-runtime`. Gives every core of the next `Runtime::run` its heap within `memory_per_core`, its stack, the state of
`rt-abi`, collection work while it is idle and finalizers at the end of each task; it also says how the process ends when
memory runs out. It registers hooks, so it is called before `Runtime::run`.

### `Arena::enter`

```rust
pub fn enter() -> ArenaGuard;
```

Starts an arena for the running code; the guard releases it. Arenas nest.

### `Arena::run`

```rust
pub fn run<F: Future>(kind: TaskKind, task: F) -> ArenaTask<F>;
```

Runs a task with an arena of its own, current only while the task runs and released when it ends or is dropped.
`TaskKind::Request` says that the task may fail alone when memory runs out (FR-012).

### `Arena::alloc`

```rust
pub fn alloc(type_id: u32, size: usize) -> NonNull<u8>;
pub fn try_alloc(type_id: u32, size: usize) -> Result<NonNull<u8>, OutOfMemory>;
```

Allocates a zeroed object in the current arena, or in the heap without one.

### `Arena::id_of`

```rust
pub fn id_of(pointer: *const u8) -> ArenaId;
```

The name of the arena that has the object, for code that goes on later with it. `ArenaId::default()` names no arena and is
the answer for an object of the heap. The name of an arena that ended is never used again.

### `Arena::resume`

```rust
pub fn resume<R>(id: ArenaId, f: impl FnOnce() -> R) -> Option<R>;
```

Runs `f` in the arena called `id`, or without an arena for the default name, and then puts the current one back. Gives
`None`, and does not run `f`, when that arena has ended.

### `Arena::contains`

```rust
pub fn contains(ptr: *const u8) -> bool;
```

True when the pointer is inside an arena block of the core. `Arena::current_holds` asks about the current arena only.

### `TypeInfo::register`

```rust
pub fn register(type_id: u32, size: u32, pointer_offsets: &'static [u32]);
```

Registers the pointer map of a type, emitted by the compiler as a static table and registered at startup. An offset with
bit 0 set is a slot that may hold something other than a pointer (the payload of a general union).

### `TypeInfo::register_table`

```rust
pub fn register_table(table: &'static [u32]);
```

Registers the types of `.rt_types` (012 `contracts/program-object.md`): the number of types and, for each one, its id, its
size, the number of its pointers and their offsets, and the places of the elements of a list. `TypeInfo::places` gives those
of a type.

### `Roots::program`

```rust
pub unsafe fn program(&mut self, report: ProgramRoots);
```

Reports the module bindings of a compiled program with its `rt_program_roots` (012 `contracts/program-object.md`). A
function registered with `Heap::add_root_source` calls it.

### `arena check in release`

```ts
rt_write_barrier: if (value - arena_lo) < arena_span && region(value) == arena { rt_arena_violation(…) }
```

The address-range test of every heap pointer store, in development and release builds.
