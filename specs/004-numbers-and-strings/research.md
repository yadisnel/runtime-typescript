# Research: 004 Numbers and strings

## R1. Shortest round-trip formatting

- Decision: an own implementation of the Ryū algorithm adapted to ECMAScript's `Number::toString` rules.
- Reason: ECMAScript requires the shortest digit string that round-trips, with its own exponent thresholds; Ryū
  produces the shortest digits and is proven correct.

## R2. UTF-16 order on WTF-8

- Decision: compare bytes until the first difference; if both bytes start code points below U+E000 or both above
  U+FFFF, byte order equals UTF-16 order; otherwise decode the two code points and compare their UTF-16 first units.
- Reason: keeps memcmp speed for ASCII and the common case.

## R3. Lazy index granularity

- Decision: one entry every 64 code units.
- Reason: a random access scans at most 64 code units; the index costs 1/16 of the string for 4-byte entries.
