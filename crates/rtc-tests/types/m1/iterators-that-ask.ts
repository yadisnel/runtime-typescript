// A loop, a spread and a pattern give nothing to `next`, and `yield*` gives what its own generator is given.

declare function asks(): Generator<number, void, boolean>;
declare function takes(): Generator<number, void, boolean | undefined>;
declare function waits(): AsyncGenerator<number, void, string>;
declare const own: { [Symbol.iterator](): { next(given: boolean): IteratorResult<number> } };
declare const free: { [Symbol.iterator](): { next(given?: boolean): IteratorResult<number> } };
declare function all(...values: number[]): void;

for (const value of asks()) value.toFixed();
for (const value of takes()) value.toFixed();
for (const value of own) value.toFixed();
for (const value of free) value.toFixed();
const spread = [...asks()];
const [first] = asks();
all(...asks());
all(...takes());
const list = Array.from(asks());

async function loop(): Promise<void> {
  for await (const value of waits()) value.toFixed();
}

function* silent(): Generator<number, void, undefined> {
  yield* asks();
  yield* takes();
}

function* same(): Generator<number, void, boolean> {
  yield* asks();
}

export { first, list, loop, same, silent, spread };
