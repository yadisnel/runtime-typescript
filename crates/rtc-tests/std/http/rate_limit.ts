// How many requests a client may make in a time (033 FR-010). These requests are of no server, whose cores count as one.
import { Ctx, HttpError, type RateLimitOptions, rateLimit } from "rt:http";
import { Duration } from "rt:time";
import { replaceClock } from "rt:time/clock";
import { type Middleware, through } from "rt:web/middleware";
import { Served } from "rt:web/served";

async function asked(step: Middleware, ip: string): Promise<string> {
  const ctx = Ctx.received$(new Request("https://a.example/"), ip, new Served(0));
  try {
    const answer = await through(ctx, step, async () => new Response("ok"));
    return await answer.text();
  } catch (error) {
    return error instanceof HttpError
      ? `${error.status} ${error.message}, ${error.headers.get("retry-after")} s`
      : "another";
  }
}

async function all(step: Middleware, ips: string[]): Promise<string> {
  const answers: string[] = [];
  for (const ip of ips) {
    answers.push(await asked(step, ip));
  }
  return answers.join(" | ");
}

function refused(options: RateLimitOptions): string {
  try {
    rateLimit(options);
    return "taken";
  } catch (error) {
    return error instanceof RangeError ? error.message : "another";
  }
}

async function refilled(): Promise<string> {
  let now: i64 = 0;
  replaceClock({ now: () => now, monotonic: () => now });
  const step = rateLimit({ limit: 1, window: Duration.millis(40) });
  const first = await all(step, ["1.1.1.1", "2.2.2.2"]);
  now = 39_000_000;
  const early = await all(step, ["1.1.1.1"]);
  now = 40_000_000;
  const late = await all(step, ["1.1.1.1", "2.2.2.2"]);
  replaceClock(null);
  return `${first} | ${early} | ${late}`;
}

export async function run(): Promise<string> {
  const window = Duration.hours(1);
  const two = rateLimit({ limit: 2, window });
  const ofNetwork = rateLimit({ limit: 1, window });
  const ofAll = rateLimit({ limit: 1, window, key: (ctx) => ctx.method, backend: "core" });
  const mapped = rateLimit({ limit: 1, window });
  return [
    await all(two, ["1.1.1.1", "1.1.1.1", "2.2.2.2", "1.1.1.1", "2.2.2.2"]),
    await all(ofNetwork, ["2001:db8:0:0:1:2:3:4", "2001:db8::9", "2001:db8:0:1::9", "::1", "::"]),
    await all(mapped, ["::ffff:1.1.1.1", "::ffff:2.2.2.2"]),
    await all(ofAll, ["1.1.1.1", "2.2.2.2"]),
    await refilled(),
    refused({ limit: 0, window }),
    refused({ limit: 1, window: Duration.nanos(0) }),
  ].join("\n");
}
