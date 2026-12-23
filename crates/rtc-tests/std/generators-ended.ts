// The last step of a generator that was closed, or that has ended before, has no value (009 FR-006). A type that leaves
// out `undefined` throws when the program reads it (JD-057).
const lines: string[] = [];
function* forever(): Generator<number, never, unknown> {
  let n = 0;
  for (;;) yield (n += 1);
}
function* over(): Generator<number, string, unknown> {
  yield* forever();
}
for (const n of forever()) {
  lines.push(`${n}`);
  if (n === 2) break;
}
const it = over();
it.next();
lines.push(JSON.stringify(it.return("x")));
const direct = forever();
direct.next();
lines.push(JSON.stringify(direct.next()));
function missing(): string {
  const it = over();
  it.return("y");
  try {
    const last = it.next();
    return last.done ? last.value : "more";
  } catch (error) {
    return error instanceof TypeError ? error.message : "other";
  }
}
lines.push(missing());
export function run(): string { return lines.join(); }
