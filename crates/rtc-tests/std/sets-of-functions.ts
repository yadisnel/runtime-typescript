// Two sets of functions in one program, and an optional call to `delete` that does not say the type of its argument.
import { Bytes } from "rt:bytes";
import { type BroadcastChannel, channel } from "rt:core";

interface Published {
  topic: string;
  data: string | Bytes;
}

type Taker = (data: string | Bytes) => void;

const topics: Map<string, Set<Taker>> = new Map();
let opened: BroadcastChannel<Published> | undefined;

function shared(): BroadcastChannel<Published> {
  opened ??= channel<Published>("sets-of-functions");
  return opened;
}

function join(topic: string, take: Taker): void {
  const takers = topics.get(topic);
  if (takers === undefined) {
    topics.set(topic, new Set([take]));
  } else {
    takers.add(take);
  }
}

function leave(topic: string, take: Taker): void {
  const takers = topics.get(topic);
  takers?.delete(take);
  if (takers?.size === 0) {
    topics.delete(topic);
  }
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const one = (data: string | Bytes): void => {
    lines.push(`one ${String(data)}`);
  };
  const two = (data: string | Bytes): void => {
    lines.push(`two ${String(data)}`);
  };
  join("a", one);
  join("a", two);
  await shared().publish({ topic: "a", data: "nobody listens" });
  for (const take of topics.get("a") ?? []) {
    take("x");
  }
  leave("a", one);
  for (const take of topics.get("a") ?? []) {
    take("y");
  }
  leave("a", two);
  leave("a", two);
  lines.push(String(topics.size));
  return lines.join("\n");
}
