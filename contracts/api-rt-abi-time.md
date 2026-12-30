# Contract: runtime functions of `rt:time`

The entry points that `rt:time` (028) calls. The conventions, the `region` parameter and the errors of memory are those of
[the other runtime functions](api-rt-abi.md).

### `rt_time_now`

```rust
extern "C" fn rt_time_now() -> i64;
```

The nanoseconds since the epoch, by the clock of the system. Before the cores start, the runtime sets this clock and
the next one (`time_entry::set_clocks`).

### `rt_time_monotonic`

```rust
extern "C" fn rt_time_monotonic() -> i64;
```

The nanoseconds of a clock that never goes back, the same one on every core.

### `rt_time_duration`

```rust
extern "C" fn rt_time_duration(s: *mut u8) -> i64;
```

The nanoseconds of the text of a duration (028 `contracts/api-rt-time.md`). The least `i64` stands for a text that is
no duration, and the next one for a duration that does not fit.

### `rt_time_name`

```rust
extern "C-unwind" fn rt_time_name(tag: *mut u8, place: i32, region: u8) -> *mut u8;
```

The name that the locale `tag` gives to a month, from 0, or the short one of a day of the week, from 12 for Monday. `tag`
passed `rt_locale_checked`.

### `rt_zone_find`

```rust
extern "C" fn rt_zone_find(name: *mut u8) -> i32;
```

The place of a zone among the names of the database, or -1. The other functions take that place.

### `rt_zone_system`

```rust
extern "C" fn rt_zone_system() -> i32;
```

The zone of the process (JD-012).

### `rt_zone_count`

```rust
extern "C" fn rt_zone_count() -> i32;
```

How many names the database has.

### `rt_zone_name`

```rust
extern "C-unwind" fn rt_zone_name(place: i32, region: u8) -> *mut u8;
```

The name of a zone.

### `rt_zone_offset`

```rust
extern "C" fn rt_zone_offset(place: i32, second: i64) -> i32;
```

The seconds east of UTC of a zone at a second since the epoch.

### `rt_zone_instant`

```rust
extern "C" fn rt_zone_instant(place: i32, local: i64) -> i64;
```

The second since the epoch at which the clocks of a zone show `local`, a second counted as in UTC: the first one of two,
and the offset before the change for a time that the clocks jump over.

### `rt_zone_next`

```rust
extern "C" fn rt_zone_next(place: i32, second: i64) -> i64;
```

The second of the first change of the clocks of a zone after another second, or the greatest `i64` when none comes.

### `rt_zone_cron`

```rust
unsafe extern "C" fn rt_zone_cron(place: i32, text: *mut u8, second: i64) -> i64;
```

The second of the first run after another second of the cron schedule `text` on the clocks of a zone (044 FR-019), the
greatest `i64` when it does not run again, or the least one when `text` is not a schedule.
