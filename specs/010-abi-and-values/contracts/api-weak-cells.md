# Contract: weak cells

The entry points of `rt-abi` for `WeakMap`, `WeakSet`, `WeakRef` and `FinalizationRegistry` (019 FR-005), under the rules
of `api-rt-abi.md`. A cell has the layout of `layouts.md`; the collector keeps it as 011 FR-011 says.

### `rt_weak_new`

```rust
extern "C-unwind" fn rt_weak_new(target: *mut u8, value: *mut u8, notice: *mut u8) -> *mut u8;
```

A weak cell with this target and this value. When a collection finds `target` dead, a microtask calls the closure of
`notice`, once for all the cells that have it; a null `notice` calls nothing. A null `target` never dies. A pointer to an
arena in any of the three ends the process, as in `rt_write_barrier`.

### `rt_weak_value`

```rust
extern "C" fn rt_weak_value(cell: *mut u8) -> *mut u8;
```

The value of a cell; null once its target died.

### `rt_weak_deref`

```rust
extern "C" fn rt_weak_deref(cell: *mut u8) -> *mut u8;
```

The same, and the target stays alive until the task and its microtasks end.
