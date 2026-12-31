// What one call of the library costs. It prints the nanoseconds of a call in each round.
import { session } from "rt:auth";
import { Bytes } from "rt:bytes";
import { LruCache } from "rt:cache";
import { HashMap } from "rt:collections";
import { defineConfig, env, loadConfig } from "rt:config";
import { base64 } from "rt:encoding";
import { Ctx } from "rt:http";
import { defineMessages } from "rt:i18n";
import { log } from "rt:log";
import { metrics } from "rt:metrics";
import { i32 } from "rt:num";
import { format, re } from "rt:text";
import { Duration, formatHttpDate, Timestamp, ZonedDateTime } from "rt:time";
import { trace } from "rt:trace";

const ROUNDS = 7;
const KEYS = 100_000;
const NANOSECONDS = 1_000_000;
/** A megabyte of text. */
const LENGTH = 1_048_576;

/** With `PARTS=1000`, a run that measures nothing says whether every call goes well. */
const parts = i32.parse(env.get("PARTS") ?? "1");
const times = new Map<string, number[]>();

/** Runs `work`, whose turns make `size` calls each and which says how many went well, and keeps what a call takes. */
async function measure(
  name: string,
  size: number,
  turns: number,
  work: (turns: number) => number | Promise<number>,
): Promise<void> {
  const run = Math.ceil(turns / parts);
  const calls = run * size;
  const rounds: number[] = [];
  while (rounds.length < ROUNDS) {
    const begin = performance.now();
    const right = await work(run);
    rounds.push((performance.now() - begin) * NANOSECONDS / calls);
    if (right !== calls) {
      throw new Error(`${name}: ${right} calls of ${calls} went well`);
    }
  }
  times.set(name, rounds);
}

function urls(calls: number): number {
  // 60 bytes each.
  const texts = Array.from(
    { length: 8 },
    (_, place) => `https://shop.example.com/products/shoes/${place}?color=red&size=42`,
  );
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    right += new URL(texts[call & 7] ?? "").pathname.length === 17 ? 1 : 0;
  }
  return right;
}

const keys = Array.from({ length: KEYS }, (_, place) => `key-${place * 7919}`);
const map = new HashMap<string, i64>();
const cache = new LruCache<string, number>({ maxEntries: KEYS });
for (const key of keys) {
  map.set(key, 1);
  cache.set(key, 1);
}

function lookups(times: number): number {
  let sum: i64 = 0;
  for (let time = 0; time < times; time += 1) {
    for (const key of keys) {
      sum += map.get(key) ?? 0;
    }
  }
  return Number(sum);
}

function cached(times: number): number {
  let sum = 0;
  for (let time = 0; time < times; time += 1) {
    for (const key of keys) {
      sum += cache.get(key) ?? 0;
    }
  }
  return sum;
}

/** Looks for what is not in a long text, once for each of its characters. */
function searched(times: number): number {
  const text = "the quick brown fox jumps over the lazy dog 0123456789 "
    .repeat(LENGTH / 55 + 1)
    .slice(0, LENGTH);
  const address = re`[a-z]+@[a-z]+\.com`;
  let right = 0;
  for (let time = 0; time < times; time += 1) {
    right += address.test(text) ? 0 : LENGTH;
  }
  return right;
}

function formatted(calls: number): number {
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    right += format("{} {} of {} in {} at {}", "order", call, 7, "Madrid", 1.5).length > 0 ? 1 : 0;
  }
  return right;
}

function encoded(times: number): number {
  const data = Bytes.from(new Uint8Array(LENGTH).fill(0xa5));
  let right = 0;
  for (let time = 0; time < times; time += 1) {
    right += base64.encode(data).length > LENGTH ? LENGTH : 0;
  }
  return right;
}

function dates(calls: number): number {
  const now = Timestamp.now();
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    right += formatHttpDate(now).length === 29 ? 1 : 0;
  }
  return right;
}

function days(calls: number): number {
  let day = ZonedDateTime.parse("2026-03-01T12:00:00+01:00[Europe/Madrid]");
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    const next = day.add({ days: (call & 1) === 0 ? 1 : -1 });
    right += next.zone === day.zone ? 1 : 0;
    day = next;
  }
  return right;
}

function refused(calls: number): number {
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    right += i32.tryParse("12x").isErr() ? 1 : 0;
  }
  return right;
}

function thrown(calls: number): number {
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    try {
      i32.parse("12x");
    } catch {
      right += 1;
    }
  }
  return right;
}

function silent(calls: number): number {
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    log.trace("nobody reads it");
    right += 1;
  }
  return right;
}

const VALUES = 1_000_000;
const integers: i32[] = Array.from(
  { length: VALUES },
  (_, place): i32 => i32.wrapping(place & 0xff),
);
const numbers: number[] = Array.from({ length: VALUES }, (_, place) => place & 0xff);
/** What the values of a list give. */
const TOTAL = numbers.reduce((sum, value) => sum + value, 0);

function integerSum(times: number): number {
  let right = 0;
  for (let time = 0; time < times; time += 1) {
    let sum: i64 = 0;
    for (const value of integers) {
      sum += value;
    }
    right += Number(sum) === TOTAL ? VALUES : 0;
  }
  return right;
}

function numberSum(times: number): number {
  let right = 0;
  for (let time = 0; time < times; time += 1) {
    let sum = 0;
    for (const value of numbers) {
      sum += value;
    }
    right += sum === TOTAL ? VALUES : 0;
  }
  return right;
}

interface Settings {
  port: i32;
  hostname: string;
  logLevel: "debug" | "info" | "warn";
  timeout: Duration;
  database: { url: string; poolSize: i32; password: string };
  features: { signUp: boolean; origins: string[] };
}

const settings = defineConfig<Settings>({
  port: { default: 3000, env: "PORT" },
  hostname: { default: "0.0.0.0" },
  logLevel: { default: "info" },
  timeout: { default: Duration.seconds(30) },
  database: {
    url: { default: "postgres://localhost/shop" },
    poolSize: { default: 10 },
    password: { default: "", secret: true },
  },
  features: { signUp: { default: true }, origins: { default: ["https://shop.example.com"] } },
});

/** Reads the settings of a program as its start does. */
function configured(calls: number): number {
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    right += loadConfig(settings).isOk() ? 1 : 0;
  }
  return right;
}

const texts = defineMessages({ greeting: "Hello, {name}, you are in {city}" }, {});

function translated(calls: number): number {
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    right += texts.t("greeting", { name: "Ada", city: "Madrid" }).length === 29 ? 1 : 0;
  }
  return right;
}

const requests = metrics.counter("bench_requests_total", "The requests of the benchmark");

function counted(calls: number): number {
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    requests.inc();
    right += 1;
  }
  return right;
}

async function spans(calls: number): Promise<number> {
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    right += await trace.span("work", async () => 1);
  }
  return right;
}

/** What a function and its promise take without a span. */
async function awaited(calls: number): Promise<number> {
  const work = async (f: () => Promise<number>): Promise<number> => await f();
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    right += await work(async () => 1);
  }
  return right;
}

const sessions = session<{ userId: string }>({
  secret: "the secret of the benchmark, which is long",
});

async function read(calls: number, cookie: string): Promise<number> {
  const request = new Request("https://shop.example.com/", { headers: { cookie } });
  let right = 0;
  for (let call = 0; call < calls; call += 1) {
    right += (await sessions.read(Ctx.of(request, {})))?.userId === "7" ? 1 : 0;
  }
  return right;
}

const signedIn = Ctx.of(new Request("https://shop.example.com/"), {});
await sessions.write(signedIn, { userId: "7" });
const [cookie = ""] = (signedIn.answered(new Response(null)).getSetCookie()[0] ?? "").split(";");

await measure("url", 1, 1_000_000, urls);
await measure("map", KEYS, 100, lookups);
await measure("cache", KEYS, 100, cached);
await measure("regex", LENGTH, 200, searched);
await measure("format", 1, 1_000_000, formatted);
await measure("base64", LENGTH, 500, encoded);
await measure("httpDate", 1, 10_000_000, dates);
await measure("day", 1, 1_000_000, days);
await measure("tryParse", 1, 10_000_000, refused);
await measure("thrown", 1, 100_000, thrown);
await measure("log", 1, 100_000_000, silent);
await measure("i32Sum", VALUES, 100, integerSum);
await measure("numberSum", VALUES, 100, numberSum);
await measure("config", 1, 1_000, configured);
await measure("message", 1, 1_000_000, translated);
await measure("counter", 1, 100_000_000, counted);
await measure("awaited", 1, 1_000_000, awaited);
await measure("span", 1, 1_000_000, spans);
await measure("session", 1, 200_000, async (calls) => await read(calls, cookie));
const series = [...times].map(
  ([name, rounds]) => `${JSON.stringify(name)}:${JSON.stringify(rounds)}`,
);
console.log(`{${series.join(",")}}`);
