# Research: 004 Numbers and strings

## R1. Shortest round-trip formatting

- Decision: the shortest digits of Rust's `core::fmt` (Grisu with the exact Dragon algorithm as its fallback), through
  the number code of teseladb-js copied as `rt-jsnum` (D-058), with ECMAScript's exponent thresholds and, between two
  shortest digit strings at the same distance, the even one (§6.1.6.1.20 step 5), which `core::fmt` does not do.
- Reason: ECMAScript requires the shortest digit string that round-trips; `core::fmt` gives it with no code of our own
  to prove, and 10^7 random doubles compared with the pinned Node.js found only the tie, now fixed.

## R2. UTF-16 order on WTF-8

- Decision: compare bytes until the first difference; if both bytes start code points below U+E000 or both above
  U+FFFF, byte order equals UTF-16 order; otherwise decode the two code points and compare their UTF-16 first units.
- Reason: keeps memcmp speed for ASCII and the common case.

## R3. Lazy index granularity

- Decision: one entry every 64 code units.
- Reason: a random access scans at most 65 code units (one more when the entry's code point is a surrogate pair split
  by the mark). Each entry has the byte offset and the UTF-16 position, 8 bytes, because a byte offset alone does not
  tell whether the pair starts at the mark or one unit before it; 64 code units take at least 64 bytes, so the index
  is at most 1/8 of the string, and ASCII strings never build one.
