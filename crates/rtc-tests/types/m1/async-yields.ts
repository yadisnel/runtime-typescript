// What an asynchronous generator yields fits the type it says it returns, whichever of the library's it names.
export async function* iterator(): AsyncIterableIterator<number> {
  yield "a";
}
export async function* iterable(): AsyncIterable<number> {
  yield* ["a"];
}
export async function* plain(): AsyncIterator<number> {
  yield "a";
}
export async function* delegated(): AsyncIterable<number> {
  yield* iterable();
  yield* (async function* () {
    yield "a";
  })();
}
export async function* later(): IterableIterator<number> {
  yield 1; // An asynchronous generator is not this one.
}
