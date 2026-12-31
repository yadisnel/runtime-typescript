// A variable of a module that each call sets and then gives its old value back. When nothing else reads it, what it gets
// stays in the request; the old value may be used in no other way, and it is the same variable that gets it back.
interface Box {
  n: number;
}

let restored: Box | null = null;
let asked: Box | null = null;
let told: Box | null = null;
let one: Box | null = null;
let other: Box | null = null;
let changed: Box | null = null;

function within(run: () => number): number {
  const old = restored;
  restored = { n: 1 };
  try {
    return run();
  } finally {
    restored = old;
  }
}

function read(): number {
  const old = asked;
  asked = { n: 2 };
  const n = asked.n;
  asked = old;
  return n;
}

function tell(): number {
  const old = told;
  told = { n: 3 };
  const n = old?.n ?? 0;
  told = old;
  return n;
}

function swap(): void {
  const old = one;
  one = { n: 4 };
  other = old;
}

function late(): number {
  let old = changed;
  changed = { n: 5 };
  const before = old;
  old = null;
  changed = before;
  return 0;
}

// The server calls it for each request.
export function fetch(): number {
  swap();
  return within(() => 6) + read() + tell() + late() + (other === null ? 0 : 1);
}
