/** A list inside itself: its text never ends in rt, which throws, and Node gives `[]` (JD-071). */
type Nested = Nested[];

export function run(): string {
  const outer: Nested = [];
  outer.push(outer);
  try {
    return `[${outer.join()}]`;
  } catch (error) {
    return error instanceof Error ? error.name : "?";
  }
}
