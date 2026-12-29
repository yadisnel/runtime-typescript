// Which pages of other origins may read an answer, and the answers to the preflight requests (033 FR-010).
import { cors, type CorsOptions, Ctx } from "rt:http";
import { Duration } from "rt:time";
import { through } from "rt:web/middleware";

const APP = "https://app.example.com";
const OTHER = "https://other.example";

async function shown(options: CorsOptions, method: string, sent: [string, string][]): Promise<string> {
  const ctx = Ctx.of(new Request("https://api.example.com/", { method, headers: sent }), {});
  const answer = await through(ctx, cors(options), async () => new Response("read", { headers: [["vary", "accept"]] }));
  const headers = [...ctx.answered(answer)].filter(([name]) => name !== "content-type");
  return [`${method} ${answer.status}`, ...headers.map(([name, value]) => `  ${name}: ${value}`)].join("\n");
}

function asks(origin: string, headers?: string): [string, string][] {
  const asked: [string, string][] = [["origin", origin], ["access-control-request-method", "PUT"]];
  return headers === undefined ? asked : [...asked, ["access-control-request-headers", headers]];
}

function refused(options: CorsOptions): string {
  try {
    cors(options);
    return "taken";
  } catch (error) {
    return error instanceof TypeError ? error.message : "another";
  }
}

export async function run(): Promise<string> {
  const one: CorsOptions = {
    origin: [APP],
    methods: ["GET", "PUT"],
    headers: ["x-token"],
    exposeHeaders: ["x-total", "etag"],
    credentials: true,
    maxAge: Duration.minutes(10),
  };
  const ending: CorsOptions = { origin: (origin) => origin.endsWith(".example") };
  return [
    await shown({}, "GET", [["origin", OTHER]]),
    await shown({}, "GET", []),
    await shown({}, "OPTIONS", asks(OTHER, "x-a, x-b")),
    await shown({}, "OPTIONS", asks(OTHER)),
    await shown({}, "OPTIONS", [["origin", OTHER]]),
    await shown(one, "GET", [["origin", APP]]),
    await shown(one, "GET", [["origin", OTHER]]),
    await shown(one, "OPTIONS", asks(APP, "x-b")),
    await shown(one, "OPTIONS", asks(OTHER, "x-b")),
    await shown(ending, "GET", [["origin", OTHER]]),
    await shown(ending, "GET", [["origin", APP]]),
    refused({ credentials: true }),
    refused({ origin: `${APP}/` }),
    refused({ origin: ["null"] }),
    refused({ origin: APP, credentials: true }),
  ].join("\n");
}
