// Any code may call a function that another one returns, so its state is in the heap. It holds the environment, and that
// holds what the function captures. The environment of one that does not suspend stays in the arena.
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

// The server calls it for each request.
export async function fetch(): Promise<number> {
  keeper(1)();
  return plain(1)(await make(1)(2));
}
