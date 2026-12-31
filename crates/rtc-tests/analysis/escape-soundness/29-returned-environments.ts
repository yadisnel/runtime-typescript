// The function that another one returns runs where its caller calls it: here, in a request that waits for its state, so all
// of it is in the arena. What it puts in a variable of the module is not.
function make(first: number): (n: number) => Promise<number> {
  async function inner(n: number): Promise<number> {
    await undefined;
    return n + first;
  }
  return async (n) => await inner(n);
}

function plain(first: number): (n: number) => number {
  return (n) => n + first;
}

const kept: { n: number }[] = [];

function keeper(first: number): () => void {
  const held = { n: first };
  return () => {
    kept.push(held);
  };
}

const later: ((n: number) => Promise<number>)[] = [];

// Any code may call what is in a variable of the module, after the request too, so its state is on the heap with the
// environment that it holds.
function lasting(first: number): (n: number) => Promise<number> {
  return async (n) => {
    await undefined;
    return n + first;
  };
}

// The server calls it for each request.
export async function fetch(): Promise<number> {
  keeper(1)();
  later.push(lasting(1));
  return plain(1)(await make(1)(2));
}
