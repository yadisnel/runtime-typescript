// A function that the caller gives gives another one, and that one gives a third or throws it: the caller knows them.
interface Box {
  n: number;
}
type Takes = (box: Box) => number;
const kept: Box[] = [];

function third(give: () => () => Takes): number {
  const box = { n: 1 };
  return give()()(box);
}

class Refusal extends Error {
  constructor(readonly takes: Takes) {
    super("refused");
  }
}

function thrown(give: () => void): number {
  const box = { n: 2 };
  try {
    give();
  } catch (error) {
    return error instanceof Refusal ? error.takes(box) : 0;
  }
  return 0;
}

function reads(): number {
  const own = { n: 3 };
  return third(() => () => (box) => box.n + own.n);
}

function keeps(): number {
  const own = { n: 4 };
  return third(() => () => (box) => kept.push(box, own));
}

function readsThrown(): number {
  return thrown(() => {
    throw new Refusal((box) => box.n);
  });
}

function keepsThrown(): number {
  const own = { n: 5 };
  return thrown(() => {
    throw new Refusal((box) => kept.push(box, own));
  });
}

// Each box is made once for both callers, so the one that keeps it decides.
export function fetch(): number {
  return reads() + keeps() + readsThrown() + keepsThrown();
}
