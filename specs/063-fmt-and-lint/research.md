# Research: 063 `rt fmt` and `rt lint`

## R1. No configuration

- Decision: D-032 and fixed severities.
- Reason: section 6.1; style debates and disabled rules disappear.

## R2. The layout does not depend on the line breaks of the source

- Decision: the same program with the same comments and blank lines has one layout. An object that starts on a new line in
  the source goes on one line when it fits.
- Reason: Prettier keeps such an object open, and with that rule the output of a first pass can change in a second one.

## R3. The output is parsed before it is written

- Decision: `rt fmt` parses what it prints and compares the syntax tree and the comments with those of the source.
- Reason: a defect of the printer gives an error instead of a changed program. The cost is a second parse.
- Alternative: trust the tests over the corpus. A program outside the corpus would have no check.
