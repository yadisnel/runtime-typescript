// An object holds a function that takes errors and another that takes none. What one of them gives is a function that its
// caller runs, though no code reads what the other gives: the item that it gets and keeps outlives the request.
interface Item {
  n: number;
}

class Failure extends Error {}

type Keep = (item: Item) => number;

interface Pair {
  usual: (n: number) => Keep;
  failed: (error: Failure) => Keep;
}

const kept: Item[] = [];

function runFailed(pair: Pair, error: Failure): number {
  const item = { n: 1 };
  pair.usual(1);
  return pair.failed(error)(item);
}

function runUsual(pair: Pair, error: Failure): number {
  const item = { n: 2 };
  pair.failed(error);
  return pair.usual(1)(item);
}

function keptByFailed(): number {
  return runFailed({ usual: (n) => () => n, failed: (_) => (item) => kept.push(item) }, new Failure("bad"));
}

function keptByUsual(): number {
  return runUsual({ usual: (_) => (item) => kept.push(item), failed: (_) => () => 0 }, new Failure("bad"));
}

// The server calls it for each request.
export function fetch(): number {
  return keptByFailed() + keptByUsual() + kept.length;
}
