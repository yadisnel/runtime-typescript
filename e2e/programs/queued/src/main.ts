// A task whose runs wait in the server of `QUEUE_URL`, or in the core without it (044 FR-010). `/add/<text>` leaves a run, with `?key=` and `?delay=` in
// milliseconds, and `/seen` has what this process did. With `STUCK`, no run of the process ends.
import { env } from "rt:config";
import { task } from "rt:http";
import { nats } from "rt:nats";
import { redis } from "rt:redis";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const variable = (name: string): string => env.get(name) ?? "";
const url = variable("QUEUE_URL");
const isStuck = variable("STUCK") !== "";
const seen: string[] = [];
const failed = new Set<string>();

interface Work {
  text: string;
  big: i64;
  at: Date;
}

const work = task(
  async ({ text, big, at }: Work) => {
    if (isStuck) {
      seen.push(`${text} is stuck`);
      await sleep(Duration.hours(1));
    }
    if (text.startsWith("fails") && !failed.has(text)) {
      failed.add(text);
      throw new Error("the first attempt fails");
    }
    // The request that asked for the run has ended by then.
    await sleep(Duration.millis(50));
    seen.push(`${text} ${big} ${at.getTime()}`);
  },
  {
    queue: url === ""
      ? "core"
      : url.startsWith("nats:")
      ? await nats.connect(url)
      : redis.connect(url),
    name: variable("QUEUE_NAME"),
    backoff: Duration.millis(100),
  },
);

export default {
  async fetch(request: Request): Promise<Response> {
    const { pathname, searchParams } = new URL(request.url);
    const [, action = "", text = ""] = pathname.split("/");
    if (action === "add") {
      const delay = Duration.millis(Number(searchParams.get("delay") ?? "0"));
      const key = searchParams.get("key");
      const input: Work = { text, big: 9_007_199_254_740_993, at: new Date(7) };
      await work.enqueue(input, key === null ? { delay } : { delay, key });
      return new Response("added");
    }
    return new Response(seen.join("\n"));
  },
};
