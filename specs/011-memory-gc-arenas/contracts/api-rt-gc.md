# Contract: the `rt-gc` crate

The Rust API the runtime and the native standard library use.

### `Heap::init_core`

```rust
pub fn init_core(core: CoreId, limit_bytes: u64);
```

Creates the heap of the current core; called from `on_core_start`.

### `Heap::alloc`

```rust
pub fn alloc(type_id: u32, size: u32) -> NonNull<u8>;
```

Allocates a heap object; may collect.

### `Heap::collect`

```rust
pub fn collect(kind: CollectKind);
```

Runs a minor or major collection now.

### `Heap::idle_work`

```rust
pub fn idle_work(budget: Duration) -> bool;
```

Does incremental work; true when work remains.

### `Heap::register_finalizer`

```rust
pub fn register_finalizer(object: NonNull<u8>, finalizer: fn(NonNull<u8>));
```

Runs `finalizer` after the object is found dead.

### `Heap::root`

```rust
pub fn root(object: NonNull<u8>) -> RootHandle;
```

Keeps an object alive from native code until the handle drops.

### `Heap::stats`

```rust
pub fn stats() -> HeapStats;
```

Per-core statistics for metrics.

### `Arena::enter`

```rust
pub fn enter() -> ArenaGuard;
```

Starts an arena for the current task; the guard releases it.

### `Arena::alloc`

```rust
pub fn alloc(type_id: u32, size: u32) -> NonNull<u8>;
```

Allocates in the current arena, or in the heap without one.

### `Arena::contains`

```rust
pub fn contains(ptr: *const u8) -> bool;
```

True when the pointer is inside an arena block of the core.

### `TypeInfo::register`

```rust
pub fn register(type_id: u32, size: u32, pointer_offsets: &'static [u32]);
```

Registers the pointer map of a type, emitted by the compiler as a static table and registered at startup.

### `arena check in release`

```ts
rt_write_barrier: if (value - arena_lo) < arena_span { rt_arena_violation(…) }
```

The address-range test of every heap pointer store, in development and release builds.
