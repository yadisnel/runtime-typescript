// An asynchronous generator gives the type of its values to the function that takes them.

async function* four(n: number): AsyncGenerator<number> {
  yield n;
}

async function* loose(n: number) {
  yield n * 2;
}

export async function squares(): Promise<number[][]> {
  const one = await Array.fromAsync(four(4), (v) => v ** 2);
  const two = await Array.fromAsync(loose(4), (v) => v ** 2);
  const three = await Array.fromAsync([1, 2], (v) => v ** 2);
  return [one, two, three];
}

export async function texts(): Promise<string[]> {
  return await Array.fromAsync(four(4), async (v, i) => `${v + i}`);
}

export async function wrong(): Promise<string[]> {
  return await Array.fromAsync(four(4), (v) => v ** 2);
}
