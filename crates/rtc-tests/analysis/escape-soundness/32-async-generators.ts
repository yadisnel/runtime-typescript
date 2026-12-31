// An async generator is no promise, and its body waits for the promises of the functions that it is given.
interface Box {
  n: number;
}
const kept: Box[] = [];

async function* over(next: () => Promise<number>): AsyncGenerator<number, void, void> {
  yield await next();
}

async function sum(): Promise<number> {
  const box = { n: 1 };
  const values = over(async () => {
    await Promise.resolve();
    kept.push(box);
    return box.n;
  });
  let all = 0;
  for await (const value of values) {
    all += value;
  }
  return all;
}

// The server calls it for each request.
export async function fetch(): Promise<number> {
  return await sum();
}
