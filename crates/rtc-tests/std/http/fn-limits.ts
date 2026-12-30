// The limits of an action (044 FR-007): how long its body is, and how many requests a client may make. These requests are of
// no server, whose cores count as one.
// @filename: a.server.ts
import { action, type Ctx } from "rt:http";
import { Duration } from "rt:time";

export const lines: string[] = [];

export const short = action((_: Ctx, text: string) => text.length, { csrf: false, bodyLimit: 6 });
export const few = action(
  (_: Ctx, text: string) => {
    lines.push(`ran with ${text}`);
  },
  { csrf: false, rateLimit: { limit: 2, window: Duration.minutes(1) } },
);
export const other = action(
  (_: Ctx) => "other",
  { csrf: false, rateLimit: { limit: 1, window: Duration.minutes(1) } },
);

// @filename: main.ts
import { action, type ActionOptions, Ctx, HttpError } from "rt:http";
import { withFunctions } from "rt:http/functions";
import { Duration } from "rt:time";
import { Served } from "rt:web/served";
import { few, lines, other, short } from "./a.server.ts";

const app = withFunctions(
  [
    { name: "short", label: "a.server.ts#short", of: short },
    { name: "few", label: "a.server.ts#few", of: few },
    { name: "other", label: "a.server.ts#other", of: other },
  ],
  { fetch: () => new Response("page") },
);

// The compiler writes the code of the inputs and the outputs for an application.
export default app;

async function show(name: string, body: string, ip: string = "192.0.2.1"): Promise<void> {
  const init: RequestInit = {
    method: "POST",
    body,
    headers: [["content-type", "application/json"]],
  };
  const request = new Request(`https://a.example/_rt/fn/${name}`, init);
  const ctx = Ctx.received$(request, ip, new Served(0));
  try {
    const answer = await app.fetch(ctx.req, ctx);
    const wait = answer.headers.get("retry-after") ?? "-";
    lines.push(`${name} ${body}: ${answer.status} ${wait} ${await answer.text()}`);
  } catch (error) {
    lines.push(`${name} ${body}: threw ${error instanceof HttpError ? error.status : "another"}`);
  }
}

function refused(options: ActionOptions): string {
  try {
    action((_: Ctx) => 1, options);
    return "taken";
  } catch (error) {
    return error instanceof RangeError ? error.message : "another";
  }
}

export async function run(): Promise<string> {
  await show("short", "\"four\"");
  await show("short", "\"fives\"");
  await show("few", "\"a\"");
  // A request that is refused later counts too.
  await show("few", "1");
  await show("few", "\"b\"");
  await show("few", "\"c\"", "192.0.2.2");
  // Each action counts its own.
  await show("other", "");
  await show("other", "");
  lines.push(refused({ bodyLimit: 0 }));
  lines.push(refused({ rateLimit: { limit: 0, window: Duration.minutes(1) } }));
  return lines.join("\n");
}
