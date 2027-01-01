// divergence: JD-143
// An object with `next` whose `[Symbol.iterator]` is `undefined`, given to `flatMap`.

export function run(): string {
  let left = 2;
  const steps = {
    [Symbol.iterator]: undefined,
    next(): IteratorResult<number> {
      left -= 1;
      return left < 0 ? { done: true, value: undefined } : { done: false, value: left };
    },
  };
  try {
    return [1].values().flatMap(() => steps).toArray().join();
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "another error";
  }
}

console.log(run());
