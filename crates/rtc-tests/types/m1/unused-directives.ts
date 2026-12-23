// A comment that expects an error on the line below, which has none (TS2578, 007 T023).

// @ts-expect-error
const first = 1;

/*
 * @ts-expect-error for a reason
 */
const second = 2;

// It names @ts-expect-error and does not start with it.
const third = "// @ts-expect-error";

// @ts-expect-error

// Another comment and an empty line are skipped.
const fourth = 4;

void [first, second, third, fourth];
