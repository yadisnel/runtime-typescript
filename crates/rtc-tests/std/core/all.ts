import { channel, coreCount, coreId, cores, local, mapCores, submitTo } from "rt:core";
import { metrics } from "rt:metrics";

// The tests run on one core that says it is two: what goes to the core 1 is copied and comes back to the same core.
const OTHER = 1;
const lines: string[] = [];

class Point {
  #norm: number;
  constructor(
    readonly x: number,
    readonly y: number,
  ) {
    this.#norm = Math.hypot(x, y);
  }
  norm(): number {
    return this.#norm;
  }
}

interface Node {
  name: string;
  next: Node | undefined;
}

class NotFound extends Error {
  override name = "NotFound";
  constructor(readonly key: string) {
    super(`no ${key}`);
  }
}

const counter = local(() => ({ calls: 0 }));

async function values(): Promise<void> {
  const list = [1, 2, 3];
  const copy = await submitTo(OTHER, () => {
    list.push(4);
    return list;
  });
  lines.push(`list ${list.join(" ")} | ${copy.join(" ")}`);
  const same = await submitTo(coreId(), () => list);
  lines.push(`same core ${same === list} ${copy === list}`);
  const key = new Point(3, 4);
  const names = new Map<Point, string>([[key, "a"]]);
  const seen = new Set(["x", "y"]);
  const found = await submitTo(OTHER, () => {
    seen.add("z");
    return { name: names.get(key) ?? "none", size: seen.size, norm: key.norm(), seen, key };
  });
  lines.push(`map ${found.name} ${found.size} ${found.norm} ${[...found.seen].join("")} ${seen.size}`);
  lines.push(`class ${found.key instanceof Point} ${found.key.norm()} ${found.key === key}`);
  const first: Node = { name: "first", next: undefined };
  first.next = { name: "second", next: first };
  const cycle = await submitTo(OTHER, () => first);
  lines.push(`cycle ${cycle.next?.next === cycle} ${cycle.next?.name ?? ""} ${cycle === first}`);
  const mixed = await submitTo(OTHER, (): (number | string | bigint | boolean | null | undefined)[] => {
    return [0.5, `text ñ ${list.length}`, 2n ** 80n, true, null, undefined, list[9]];
  });
  lines.push(`mixed ${mixed.map((value) => String(value)).join(" ")}`);
  const half: { size: number | string; isOpen: boolean | string; next: number | undefined } = {
    size: 2.5,
    isOpen: true,
    next: 7,
  };
  const fields = await submitTo(OTHER, () => half);
  lines.push(`fields ${fields.size} ${fields.isOpen} ${fields.next ?? "none"} ${fields === half}`);
  const when = new Date(86_400_000);
  const bytes = new Uint8Array([1, 2, 250]);
  const rest = await submitTo(OTHER, () => ({ at: when.toISOString(), bytes: bytes.map((b) => b + 1) }));
  lines.push(`rest ${rest.at} ${rest.bytes.join(" ")}`);
}

async function failures(): Promise<void> {
  try {
    await submitTo(OTHER, async (): Promise<number> => {
      throw new NotFound("k");
    });
  } catch (error) {
    if (error instanceof NotFound) {
      lines.push(`error ${error.name} ${error.message} ${error.key}`);
    }
  }
  try {
    await submitTo(9, () => 1);
  } catch (error) {
    if (error instanceof Error) {
      lines.push(`no core ${error.name} ${error.code ?? "-"}`);
    }
  }
}

async function everywhere(): Promise<void> {
  lines.push(`cores ${cores().join(" ")} ${coreCount()} ${coreId()}`);
  const all = await mapCores(async () => {
    counter().calls += 1;
    return counter().calls;
  });
  lines.push(`every core ${all.join(" ")}`);
  const ids: i32[] = await mapCores(() => coreId());
  const one: number = await submitTo(OTHER, () => 1);
  lines.push(`numbers ${ids.join(" ")} ${one}`);
}

async function messages(): Promise<void> {
  const news = channel<{ text: string }>("news", { capacity: 2 });
  const heard: string[] = [];
  const subscription = news.subscribe((message) => {
    heard.push(message.text);
    message.text = "changed";
  });
  const sent = { text: "one" };
  await news.publish(sent);
  lines.push(`heard ${heard.join(" ")} | ${sent.text}`);
  subscription.unsubscribe();
  subscription.unsubscribe();
  const loop = news.messages();
  await news.publish({ text: "two" });
  await news.publish({ text: "three" });
  news.close();
  const read: string[] = [];
  for await (const message of loop) {
    read.push(message.text);
  }
  const lost = (await metrics.collect()).split("\n").filter((line) => line.startsWith("rt_channel_dropped_total"));
  lines.push(`read ${read.join(" ")} | ${heard.join(" ")} | ${lost.join(" ")}`);
  for (const wrong of [() => news.subscribe(() => {}), () => channel<number>("news"), () => channel<number>("n", { capacity: 0 })]) {
    try {
      wrong();
    } catch (error) {
      lines.push(error instanceof Error ? `${error.name} ${error.code ?? "-"}` : "");
    }
  }
}

export async function run(): Promise<string> {
  await values();
  await failures();
  await everywhere();
  await messages();
  return lines.join("\n");
}
