// `cached`: the keys, the life of a result and those who ask for it at once.
import { cached } from "rt:cache";
import { HashMap } from "rt:collections";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];

interface Query {
  text: string;
  page: i32;
  tags?: string[];
}

/** How many times a function ran for what `calls` ask of it. */
async function runs(name: string, count: () => number, calls: () => Promise<unknown>[]): Promise<
  void
> {
  const before = count();
  for (const call of calls()) {
    await call;
  }
  lines.push(`${name}: ${count() - before}`);
}

async function keys(): Promise<void> {
  let count = 0;
  const find = cached(async (query: Query) => {
    count += 1;
    return `${query.text} ${query.page}`;
  });
  const add = cached((a: number, b: number) => {
    count += 1;
    return a + b;
  });
  const total = cached((all: HashMap<string, number>) => {
    count += 1;
    return `${all.size}`;
  });
  const lower = cached(
    (text: string) => {
      count += 1;
      return text.toLowerCase();
    },
    { key: (text) => text.toLowerCase() },
  );
  const made = (text: string): string => [...text].join("");
  await runs(
    "equal objects",
    () => count,
    () => [find({ text: "a", page: 1 }), find({ text: made("a"), page: 1 })],
  );
  await runs(
    "other fields",
    () => count,
    () => [
      find({ text: "a", page: 2 }),
      find({ text: "a1", page: 2 }),
      find({ text: "a", page: 1, tags: [] }),
      find({ text: "a", page: 1, tags: [""] }),
      find({ text: "a", page: 1, tags: ["b", "c"] }),
      find({ text: "a", page: 1, tags: ["bc"] }),
    ],
  );
  await runs("numbers", () => count, () => [add(1, 23), add(12, 3), add(1, 23)]);
  // Each map keeps its entries out of sight of the program, and they are part of the key.
  await runs(
    "maps",
    () => count,
    () => [
      total(new HashMap([["a", 1]])),
      total(new HashMap([["b", 1]])),
      total(new HashMap([["a", 1], ["b", 2]])),
    ],
  );
  await runs("own key", () => count, () => [lower("ABC"), lower("abc")]);
}

async function readers(): Promise<void> {
  let count = 0;
  const slow = cached(async (name: string) => {
    count += 1;
    await sleep(Duration.seconds(1));
    return { name, list: [1, 2] };
  });
  const [first, second] = await Promise.all([slow("x"), slow("x")]);
  first.list.push(3);
  const third = await slow("x");
  lines.push(`at once: ${count}, ${first.list.length} ${second.list.length} ${third.list.length}`);
}

async function life(): Promise<void> {
  let count = 0;
  const counted = cached(
    async () => {
      count += 1;
      if (count === 3) {
        throw new Error("no third");
      }
      return count;
    },
    { life: { revalidate: Duration.seconds(10), expire: Duration.seconds(60) } },
  );
  const seen: string[] = [];
  const read = async (): Promise<void> => {
    try {
      seen.push(`${await counted()}`);
    } catch (error) {
      seen.push(error instanceof Error ? error.message : "no error");
    }
  };
  await read();
  await sleep(Duration.seconds(9));
  await read();
  // It is old: this one gets it, and the next one gets the new one.
  await sleep(Duration.seconds(2));
  await read();
  await sleep(Duration.seconds(1));
  await read();
  // The third fails in the background, and the second one stays.
  await sleep(Duration.seconds(20));
  await read();
  await sleep(Duration.seconds(1));
  await read();
  await sleep(Duration.seconds(100));
  await read();
  lines.push(`life: ${seen.join(" ")}`);
}

/** A result made of others is no older than they may be, unless its function says how long it lasts. */
async function nestedLife(): Promise<void> {
  let count = 0;
  const part = cached(
    async () => {
      count += 1;
      return count;
    },
    { life: { revalidate: Duration.seconds(10), expire: Duration.seconds(20) } },
  );
  const middle = cached(async () => await part());
  const whole = cached(async () => await middle());
  const own = cached(async () => await part(), { life: { revalidate: Duration.seconds(60) } });
  const seen: number[] = [];
  const kept: number[] = [];
  const read = async (): Promise<void> => {
    seen.push(await whole());
    kept.push(await own());
  };
  await read();
  await sleep(Duration.seconds(11));
  await read();
  await sleep(Duration.seconds(1));
  await read();
  await sleep(Duration.seconds(30));
  await read();
  lines.push(`nested life: ${seen.join(" ")}, own ${kept.join(" ")}`);
}

async function failures(): Promise<void> {
  let count = 0;
  const failing = cached(async () => {
    count += 1;
    if (count === 1) {
      throw new TypeError("once");
    }
    return count;
  });
  const all = await Promise.allSettled([failing(), failing()]);
  lines.push(`failures: ${all.map((one) => one.status).join(" ")}, then ${await failing()}`);
}

export async function run(): Promise<string> {
  await keys();
  await readers();
  await life();
  await nestedLife();
  await failures();
  return lines.join("\n");
}
