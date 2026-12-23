// Passed to a native function: one that may keep its arguments, and one known to read them.
declare function register(value: { n: number }): void;
// The server calls it for each request.
export function fetch(): number {
  const given = { n: 1 };
  const printed = { n: 2 };
  const counted = { n: 3 };
  register(given);
  console.log(printed);
  return JSON.stringify(printed).length + Object.keys(counted).length;
}
