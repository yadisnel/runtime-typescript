// A `for await` over a value that may have an asynchronous iterator or a plain one.
const lines: string[] = [];

async function* counted(last: number): AsyncGenerator<number, void, void> {
  try {
    for (let at = 1; at <= last; at += 1) {
      yield at;
    }
  } finally {
    lines.push("closed");
  }
}

async function sum(items: AsyncIterable<number> | Iterable<number>, most: number): Promise<number> {
  let total = 0;
  for await (const item of items) {
    if (item > most) {
      break;
    }
    total += item;
  }
  return total;
}

async function joined(items: AsyncIterable<string> | Iterable<string | Promise<string>>): Promise<
  string
> {
  let text = "";
  for await (const item of items) {
    text += `<${item}>`;
  }
  return text;
}

async function* both<T>(items: AsyncIterable<T> | T[]): AsyncGenerator<T, void, void> {
  yield* items;
  for await (const item of items) {
    yield item;
  }
}

export async function run(): Promise<string> {
  lines.push(`${await sum([1, 2, 3], 9)} ${await sum(new Set([4, 5, 6]), 5)}`);
  lines.push(`${await sum(counted(4), 9)}`);
  lines.push(`${await sum(counted(4), 2)}`);
  lines.push(await joined("añ"));
  lines.push(await joined(["now", Promise.resolve("later")]));
  try {
    await joined([Promise.reject(new Error("no"))]);
  } catch (error) {
    lines.push(String(error));
  }
  let all = "";
  for await (const item of both([1, 2])) {
    all += `${item} `;
  }
  lines.push(all);
  return lines.join("\n");
}
