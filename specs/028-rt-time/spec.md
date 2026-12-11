# Specification 028: `rt:time`

**Branch**: `028-rt-time` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: the `rt:time` row of section 12.1 (`Instant`, `Duration`, dates with time zone in the style of Temporal, formatting and parsing).

## Summary

`rt:time` has a monotonic `Instant` for measuring, a `Timestamp` for points in real time, `Duration`, and the
Temporal-style calendar types `PlainDate`, `PlainTime`, `PlainDateTime` and `ZonedDateTime` with `TimeZone` over the
IANA time zone database embedded in the executable. Arithmetic follows the TC39 Temporal proposal for the ISO
calendar: calendar units in wall time, exact units in elapsed time, explicit disambiguation for daylight saving gaps
and overlaps. HTTP and RFC 2822 dates are parsed and formatted here. Every function reads one `clock`, which tests
replace. The zone database and the generator come from TeselaDB's `teseladb-tz` and `teseladb-tzgen`, copied to
`rt-tz` and `rt-tzgen` (`docs/origin.md`).

## User stories

### Story 1: dates and zones that do not surprise (P1)

As a developer of a booking system, I want to add a day across a daylight saving change and get the next calendar day at the same wall time.

Independent test: the Temporal test262 subset for the ISO calendar adapted to this API, and zone tests for every IANA zone.

Acceptance scenarios:

1. Given `2026-03-28T10:00[Europe/Madrid]`, when one day is added, then the result is `2026-03-29T10:00+02:00[Europe/Madrid]` (23 hours later).
2. Given `2026-03-29T02:30` in `Europe/Madrid` (a gap) with `reject`, then `RangeError` `ERR_TZ_GAP` is thrown.

### Story 2: durations from configuration (P2)

As a developer, I want `Duration.parse("10m")` and the same syntax in `rt.toml`.

Independent test: the duration grammar table.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-time.md` exists with its behaviour.
- **FR-002**: Calendar arithmetic, rounding and disambiguation follow the Temporal proposal for the ISO 8601 calendar.
- **FR-003**: The IANA time zone database is embedded at its pinned release, compiled by `rt-tzgen`, and only the zones the program can name are kept when every zone argument is a literal; otherwise all zones (about 100 KiB compressed).
- **FR-004**: `Instant` reads `CLOCK_MONOTONIC` and `Timestamp` `CLOCK_REALTIME` through the core's cached clock with nanosecond precision when asked.
- **FR-005**: Format patterns follow the contract table (`yyyy`, `MM`, `dd`, `HH`, `mm`, `ss`, `SSS`, `EEE`, `MMMM`, `XXX`, `VV`) with locale names from `rt-cldr` for embedded locales.
- **FR-006**: `Duration.parse` accepts the short form and ISO 8601; literal arguments are parsed at compile time (`time::bad-duration`).
- **FR-007**: Every type serializes to JSON as its ISO string and parses from it in `rt:json`; `rt:sql` maps them to date, time and timestamp columns.
- **FR-008**: All functions read `clock`, which `rt:test` replaces with a controllable clock.

### Success criteria

- **SC-001**: Every symbol has tests; the adapted Temporal tests pass; every zone's transitions between 1970 and 2037 match the IANA reference `zdump` output.
- **SC-002**: `formatHttpDate` under 20 ns per call (cached).
- **SC-003**: Adding a calendar day to a `ZonedDateTime` under 200 ns.

## Edge cases

- Leap seconds: not represented, as in Temporal and POSIX time.
- Years beyond ±271821: `RangeError` `ERR_TIME_RANGE`.
