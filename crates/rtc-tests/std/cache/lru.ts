// The cache of a core.
import { cache, LruCache } from "rt:cache";
import { Duration } from "rt:time";
import { replaceClock } from "rt:time/clock";

let now: i64 = 1;

function told(
  own: { stats(): { hits: i64; misses: i64; evictions: i64; expirations: i64 } },
): string {
  const { hits, misses, evictions, expirations } = own.stats();
  return `${hits} ${misses} ${evictions} ${expirations}`;
}

function limits(): string[] {
  const own = new LruCache<string, i64>({ maxEntries: 3 });
  for (const name of ["a", "b", "c"]) {
    own.set(name, 1);
  }
  own.get("a");
  own.has("b");
  own.set("d", 4);
  const kept = ["a", "b", "c", "d"].filter((name) => own.has(name)).join("");
  // The oldest, the one in the middle and the newest go out of the list.
  own.set("e", 5);
  own.get("a");
  own.get("d");
  own.get("missing");
  own.set("f", 6);
  const later = ["a", "b", "c", "d", "e", "f"].filter((name) => own.has(name)).join("");
  own.set("a", 7);
  const lines = [`${kept} ${later} ${own.get("a")} ${own.size} ${told(own)}`];
  lines.push(`${own.delete("d")} ${own.delete("d")} ${own.size}`);
  own.clear();
  own.set("z", 1);
  return [...lines, `${own.size} ${own.get("a")} ${own.get("z")}`];
}

function weights(): string {
  const own = new LruCache<i64, i64>({ maxBytes: 10, sizeOf: (value) => value });
  own.set(1, 4);
  own.set(2, 4);
  const two = `${own.size} ${own.bytes}`;
  own.set(3, 6);
  const three = `${own.size} ${own.bytes} ${own.has(1)} ${own.has(2)}`;
  own.set(3, 11);
  return `${two}, ${three}, ${own.size} ${own.bytes} ${own.has(3)} ${told(own)}`;
}

function times(): string[] {
  const own = new LruCache<string, string>({ ttl: Duration.seconds(10) });
  own.set("a", "ten");
  own.set("b", "one", Duration.seconds(1));
  now += 1_000_000_000;
  const first = `${own.get("a")} ${own.has("b")} ${own.size}`;
  now += 9_000_000_000;
  const second = `${own.get("a")} ${own.delete("a")} ${own.size} ${told(own)}`;
  own.set("c", "x");
  now += 10_000_000_000;
  return [first, second, `${own.delete("c")} ${own.size}`];
}

async function failure(work: () => unknown): Promise<string> {
  try {
    await work();
    return "none";
  } catch (error) {
    return error instanceof Error ? `${error.name}: ${error.message}` : "another";
  }
}

async function loads(): Promise<string[]> {
  const own = new LruCache<string, string | undefined>({});
  let calls: i64 = 0;
  const load = async (key: string): Promise<string | undefined> => {
    calls += 1;
    await Promise.resolve();
    return key === "none" ? undefined : key.toUpperCase();
  };
  const all = await Promise.all([
    own.getOrLoad("a", load),
    own.getOrLoad("a", load),
    own.getOrLoad("b", load),
  ]);
  const again = await own.getOrLoad("a", load);
  const lines = [`${all.join()} ${again} ${calls} ${told(own)}`];

  await own.getOrLoad("none", load);
  await own.getOrLoad("none", load);
  lines.push(`undefined is a value: ${calls} ${own.has("none")}`);

  const late = own.getOrLoad("set", load);
  own.set("set", "mine");
  lines.push(`${await late} ${own.get("set")}`);
  const gone = own.getOrLoad("gone", load);
  own.clear();
  lines.push(`${await gone} ${own.has("gone")} ${own.size}`);

  const wrong = async (): Promise<string> => {
    calls += 1;
    await Promise.resolve();
    throw new Error("no data");
  };
  const before = calls;
  const failed = await Promise.all([
    failure(() => own.getOrLoad("bad", wrong)),
    failure(() => own.getOrLoad("bad", wrong)),
  ]);
  lines.push(`${failed.join()} ${calls - before} ${await own.getOrLoad("bad", load)}`);

  await own.getOrLoad("short", load, Duration.seconds(1));
  now += 1_000_000_000;
  lines.push(`${own.has("short")} ${own.has("bad")}`);
  // What the load itself writes says more than what it gives.
  const given = await own.getOrLoad("own", async () => {
    own.set("own", "written");
    return "given";
  }, Duration.days(106_751));
  // The longest time there is ends after the clock does.
  own.set("long", "for ever", Duration.days(106_751));
  lines.push(`${given} ${own.get("own")} ${own.get("long")}`);
  return lines;
}

async function memos(): Promise<string[]> {
  let calls: i64 = 0;
  const priced = cache.memo(
    async (n: number, of: { a: number; b?: string }) => {
      calls += 1;
      await Promise.resolve();
      return n * of.a;
    },
    { ttl: Duration.seconds(5), maxEntries: 10 },
  );
  const together = await Promise.all([
    priced(2, { a: 3 }),
    priced(2, { a: 3 }),
    priced(2, { a: 4 }),
  ]);
  const lines = [`${together.join()} ${await priced(2, { a: 3 })} ${calls}`];
  now += 5_000_000_000;
  lines.push(`${await priced(2, { a: 3 })} ${calls}`);
  // A list is no key, so the program says which one it is.
  const total = cache.memo(
    async (all: number[]) => {
      calls += 1;
      return all.reduce((sum, one) => sum + one, 0);
    },
    { ttl: Duration.seconds(5), key: (all) => all.join() },
  );
  lines.push(`${await total([1, 2])} ${await total([1, 2])} ${await total([3])} ${calls}`);
  // Two keys with the same values are the same key.
  const points = new LruCache<{ x: i64 }, string>({});
  points.set({ x: 1 }, "one");
  lines.push(`${points.get({ x: 1 })} ${points.has({ x: 2 })}`);
  return lines;
}

async function errors(): Promise<string[]> {
  const users = cache.local<i64, string>("users", { maxEntries: 2 });
  users().set(1, "Ada");
  const other = cache.local<i64, string>("users", {});
  const own = new LruCache<string, i64>({ sizeOf: (value) => value });
  return [
    `${users().get(1)} ${users() === users()}`,
    await failure(() => other()),
    await failure(() => new LruCache<string, string>({ maxEntries: 0 })),
    await failure(() => new LruCache<string, string>({ maxBytes: 5 })),
    await failure(() => new LruCache<string, string>({ ttl: Duration.ZERO })),
    await failure(() => own.set("a", -1)),
    await failure(() => own.set("a", 1, Duration.seconds(-1))),
  ];
}

export async function run(): Promise<string> {
  replaceClock({ now: () => now, monotonic: () => now });
  const lines = [
    ...limits(),
    weights(),
    ...times(),
    ...await loads(),
    ...await memos(),
    ...await errors(),
  ];
  replaceClock(null);
  return lines.join("\n");
}
