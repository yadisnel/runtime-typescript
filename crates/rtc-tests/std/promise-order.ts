// The order of the microtasks of `then`, `await` and what settles a promise (009 FR-004, FR-005).
const log: string[] = [];

function note(text: string): void {
  log.push(text);
}

function taken(): string {
  return log.splice(0).join(" ");
}

// The callbacks of one promise run in the order they were registered, also those of a promise settled before.
async function registered(): Promise<string> {
  const { promise, resolve } = Promise.withResolvers<number>();
  const all: Promise<void>[] = [];
  for (let i = 0; i < 3; i++) {
    all.push(promise.then((value) => note(`${i}:${value}`)));
  }
  const waits = async (name: string): Promise<void> => note(`${name}:${await promise}`);
  all.push(waits("await"));
  all.push(promise.then((value) => note(`last:${value}`)));
  note("before");
  resolve(7);
  resolve(8);
  note("after");
  all.push(promise.then((value) => note(`settled:${value}`)));
  await Promise.all(all);
  return taken();
}

// Two chains take turns, one step of each.
async function chains(): Promise<string> {
  const step = (text: string) => (): void => note(text);
  const a = Promise.resolve().then(step("a1")).then(step("a2")).then(step("a3"));
  const b = Promise.resolve().then(step("b1")).then(step("b2")).then(step("b3"));
  await Promise.all([a, b]);
  return taken();
}

// A callback that gives a promise takes three turns, and one that gives a value takes one.
async function adopted(): Promise<string> {
  const slow = Promise.resolve()
    .then(() => Promise.resolve("inner"))
    .then((value) => note(value));
  let fast = Promise.resolve();
  for (let i = 1; i <= 5; i++) {
    fast = fast.then(() => note(`${i}`));
  }
  await Promise.all([slow, fast]);
  return taken();
}

// A rejection goes through the `then` that does not take it, one turn for each.
async function rejected(): Promise<string> {
  const failed = Promise.reject<number>(new Error("no"))
    .then(() => note("never"))
    .finally(() => note("finally"))
    .catch((error: unknown) => note(error instanceof Error ? error.message : "other"));
  let turns = Promise.resolve();
  for (let i = 1; i <= 6; i++) {
    turns = turns.then(() => note(`${i}`));
  }
  await Promise.all([failed, turns]);
  return taken();
}

// What a function keeps across its waits is its own, while others run between them.
async function worker(name: string, rounds: number): Promise<number> {
  let total = 0;
  const seen: string[] = [];
  for (let i = 0; i < rounds; i++) {
    const before = `${name}${i}`;
    try {
      total += await (i === 1 ? Promise.reject<number>(new Error(before)) : i * 10);
    } catch (error) {
      seen.push(error instanceof Error && error.message === before ? "same" : "other");
      total += await 1;
    } finally {
      await null;
      seen.push(before);
    }
  }
  note(`${name}=${total}(${seen.join()})`);
  return total;
}

async function together(): Promise<string> {
  const totals = await Promise.all([worker("x", 3), worker("y", 2), worker("z", 4)]);
  note(`${totals[0]}+${totals[1]}+${totals[2]}`);
  const first = await Promise.race([worker("slow", 3), worker("quick", 1)]);
  note(`first ${first}`);
  return taken();
}

export async function run(): Promise<string> {
  const parts = [await registered(), await chains(), await adopted(), await rejected(), await together()];
  return parts.join(" | ");
}
