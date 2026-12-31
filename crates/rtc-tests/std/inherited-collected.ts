// What inherits its text from `Object`, and what an inner function left in a variable without a type, before and after a
// collection. The core collects while it waits for the promise of `run`, and the registry tells that it did.
interface Shown {
  toString(): string;
}

interface Local {
  size: number;
  toLocaleString(): string;
}

class Plain {
  readonly names = ["a", "b"];
}

class Own {
  readonly names = ["own"];
  toString(): string {
    return this.names.join();
  }
}

const COUNT = 50;
const shown: Shown[] = [];
const local: Local[] = [];
const errors: Error[] = [];

function fill(): void {
  const text = ["writ", "ten"].join("");
  const empty: Shown = {};
  const written: Shown = { toString: () => text };
  shown.push(empty, new Plain(), new Own(), written, { ...empty }, { ...written });
  local.push({ size: 1 }, { size: 2, toLocaleString: () => text });
  errors.push({ name: ["Pl", "ain"].join(""), message: text, stack: ["a", "t"].join("") }, new RangeError(text));
}

function untyped(): string {
  let kept;
  kept = { name: ["fir", "st"].join("") };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  try {
    let other;
    other = kept;
    return other.name;
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "other";
  }
}

function told(): string {
  return [
    ...shown.map((one) => `${one.toString()} ${one}`),
    ...local.map((one) => `${one.size} ${one.toLocaleString()}`),
    ...errors.map((one) => `${one.toString()} ${one.name} ${one.message}`),
    untyped(),
  ].join("\n");
}

let collected: () => void = () => {};
const registry = new FinalizationRegistry<number>(() => collected());

function lose(): void {
  for (let i = 0; i < COUNT; i++) {
    registry.register(new Plain(), i);
  }
}

export async function run(): Promise<string> {
  fill();
  const before = told();
  const wait = new Promise<void>((resolve) => {
    collected = resolve;
  });
  lose();
  await wait;
  const after = told();
  return `${before}\n${before === after}`;
}
