# Tasks: 028 `rt:time`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] Temporal test subset adapted to the API and `zdump` comparisons for every zone; fail first (FR-002, FR-003, SC-001)

## Phase 2: the module

- [x] T002 `crates/rt-tz` and `crates/rt-tzgen`: copy from TeselaDB at `a89358192` with rows in `docs/origin.md`; tzdata release pinned (FR-003)
- [ ] T003 [US1] `std/time/`: `Duration`, `Duration.nanos`, `Duration.micros`, `Duration.millis`, `Duration.seconds`, `Duration.minutes`, `Duration.hours`, `Duration.days`, `Duration.parse`, `Duration.ZERO`, `Duration.prototype.totalNanos`, `Duration.prototype.totalMillis`, `Duration.prototype.totalSeconds`, `Duration.prototype.add` (FR-001, FR-006)
- [ ] T004 [US1] `std/time/`: `Duration.prototype.sub`, `Duration.prototype.mul`, `Duration.prototype.div`, `Duration.prototype.compare`, `Duration.prototype.isZero`, `Duration.prototype.isNegative`, `Duration.prototype.abs`, `Duration.prototype.toString`, `Duration.prototype.toISO`, `Duration.prototype.toJSON`, `Instant`, `Instant.now`, `Instant.prototype.elapsed`, `Instant.prototype.since` (FR-001, FR-004, FR-006)
- [ ] T005 [US1] `std/time/`: `Instant.prototype.add`, `Instant.prototype.sub`, `Instant.prototype.compare`, `Timestamp`, `Timestamp.now`, `Timestamp.fromEpochMillis`, `Timestamp.fromEpochSeconds`, `Timestamp.fromEpochNanos`, `Timestamp.parse`, `Timestamp.fromDate`, `Timestamp.prototype.epochMillis`, `Timestamp.prototype.epochSeconds`, `Timestamp.prototype.epochNanos`, `Timestamp.prototype.add` (FR-001, FR-004)
- [ ] T006 [US1] `std/time/`: `Timestamp.prototype.sub`, `Timestamp.prototype.until`, `Timestamp.prototype.compare`, `Timestamp.prototype.toZoned`, `Timestamp.prototype.toString`, `Timestamp.prototype.toJSON`, `Timestamp.prototype.toDate`, `PlainDate`, `PlainDate.parse`, `PlainDate.today`, `PlainDate.prototype.year`, `PlainDate.prototype.month`, `PlainDate.prototype.day`, `PlainDate.prototype.dayOfWeek` (FR-001, FR-002, FR-004)
- [ ] T007 [US1] `std/time/`: `PlainDate.prototype.dayOfYear`, `PlainDate.prototype.weekOfYear`, `PlainDate.prototype.daysInMonth`, `PlainDate.prototype.inLeapYear`, `PlainDate.prototype.add`, `PlainDate.prototype.subtract`, `PlainDate.prototype.until`, `PlainDate.prototype.with`, `PlainDate.prototype.compare`, `PlainDate.prototype.equals`, `PlainDate.prototype.toPlainDateTime`, `PlainDate.prototype.toZoned`, `PlainDate.prototype.toString`, `PlainDate.prototype.toJSON` (FR-001, FR-002, FR-005)
- [ ] T008 [US1] `std/time/`: `PlainDate.prototype.format`, `PlainTime`, `PlainTime.parse`, `PlainTime.prototype.hour`, `PlainTime.prototype.minute`, `PlainTime.prototype.second`, `PlainTime.prototype.nanosecond`, `PlainTime.prototype.add`, `PlainTime.prototype.compare`, `PlainTime.prototype.toString`, `PlainTime.prototype.format`, `PlainDateTime`, `PlainDateTime.parse`, `PlainDateTime.prototype.date` (FR-001, FR-002, FR-005)
- [ ] T009 [US1] `std/time/`: `PlainDateTime.prototype.time`, `PlainDateTime.prototype.add`, `PlainDateTime.prototype.compare`, `PlainDateTime.prototype.toZoned`, `PlainDateTime.prototype.toString`, `PlainDateTime.prototype.format`, `ZonedDateTime`, `ZonedDateTime.now`, `ZonedDateTime.parse`, `ZonedDateTime.prototype.zone`, `ZonedDateTime.prototype.offsetSeconds`, `ZonedDateTime.prototype.timestamp`, `ZonedDateTime.prototype.dateTime`, `ZonedDateTime.prototype.add` (FR-001, FR-002, FR-005)
- [ ] T010 [US1] `std/time/`: `ZonedDateTime.prototype.withZone`, `ZonedDateTime.prototype.startOfDay`, `ZonedDateTime.prototype.compare`, `ZonedDateTime.prototype.toString`, `ZonedDateTime.prototype.toJSON`, `ZonedDateTime.prototype.format`, `ZonedDateTime.prototype.toHttpDate`, `TimeZone`, `TimeZone.of`, `TimeZone.UTC`, `TimeZone.system`, `TimeZone.ids`, `TimeZone.prototype.id`, `TimeZone.prototype.offsetAt` (FR-001, FR-002, FR-005)
- [ ] T011 [US1] `std/time/`: `TimeZone.prototype.transitions`, `parseHttpDate`, `formatHttpDate`, `parseRfc2822`, `clock` (FR-001, FR-005, FR-008)
- [ ] T012 `crates/rt-tz/src/packed.rs`: zone pruning when every zone argument is a literal (FR-003). The Rust part is done and tested. Left for `rtc-driver`: collect the literals that reach a zone argument (`TimeZone.of`, `toZoned`, `withZone`, `today`, `now` and the zone in the brackets of a literal given to `ZonedDateTime.parse`) and add `UTC`; call `rt_tz::pack(&names) -> Result<Vec<u8>, &str>`, whose error is the first name that is not in the database, for the diagnostic of an unknown zone; put the bytes in the executable as a constant, with no alignment needed; and at the start of the program open them once with `rt_tz::Database::open(&'static [u8]) -> Option<Database>`, whose `named(&str) -> Option<Zone>`, `names()` and `version()` take the place of `rt_tz::Zone::named`, `rt_tz::names` and `rt_tz::version`. The whole database stays when a zone argument is not a literal, when a text that is not a literal is parsed as a `ZonedDateTime`, and when the program uses `TimeZone.system` or `TimeZone.ids`, because `TZ` is read when the program starts
- [ ] T013 [US2] compile-time `Duration.parse` of literals and the `time::bad-duration` diagnostic (FR-006)
- [ ] T014 `std/time/tests/json_sql.test.ts` round trips first, then the JSON and SQL mappings used by 026 and 036 (FR-007)
- [ ] T015 `clock` replacement hook for 055 (FR-008)

## Phase 3: closing
- [ ] T016 `docs/tracking.md`: benchmarks of HTTP dates and zoned arithmetic (SC-002, SC-003)
- [ ] T017 coverage of `std/time/` and `rt-tz` at 95 % (SC-001)

