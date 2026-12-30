// What the browsers send of the pages: their Web Vitals and their errors.
import { Ctx, HttpError, onRequestError } from "rt:http";
import { metrics } from "rt:metrics";
import "rt:metrics/vitals";
import "rt:trace/client_errors";
import { type Place, routed } from "rt:web/router";

const HERE: Place = { route: -1, fixed: ["items"], after: [1], parameter: -1, rest: -1, scope: 0 };
const ITEMS: Place = { route: -1, fixed: [], after: [], parameter: 2, rest: -1, scope: 0 };
const ITEM: Place = { route: 0, fixed: [], after: [], parameter: -1, rest: -1, scope: 0 };
const VITALS = "/_rt/vitals";
const ERRORS = "/_rt/client-errors";

const app = routed(
  {
    hosts: [],
    tree: [HERE, ITEMS, ITEM],
    routes: [{ pattern: "/items/:id", methods: ["GET"], scope: 0 }],
  },
  async () => new Response("the handler"),
  async () => new Response("the middleware"),
);

async function sent(path: string, method: string, body: string | null): Promise<string> {
  const request = new Request(`https://a.example${path}`, { method, body });
  try {
    const answer = await app.fetch(request, Ctx.of(request, {}));
    return `${answer.status} ${answer.headers.get("cache-control")} [${await answer.text()}]`;
  } catch (error) {
    return error instanceof HttpError
      ? `${error.status} ${error.message} ${error.headers.get("allow") ?? "-"}`
      : "another error";
  }
}

async function vitals(): Promise<string[]> {
  const answers: string[] = [];
  for (const body of [
    '{"path":"/items/7?key=secret","lcp":2100,"inp":120,"cls":0.02,"fcp":900.5,"ttfb":90}',
    '{"path":"/items/8","lcp":7000}',
    '{"path":"/wp-login.php","cls":0}',
    '{"path":"no path","ttfb":0}',
    '{"path":"/items/7","lcp":-1}',
    '{"path":"/items/7","ttfb":10,"cls":1001}',
    '{"path":"/items/7","lcp":"1"}',
    '{"lcp":1}',
    "{",
    `{"path":"/${"a".repeat(5000)}"}`,
  ]) {
    answers.push(await sent(VITALS, "POST", body));
  }
  answers.push(await sent(VITALS, "GET", null));
  const text = await metrics.collect();
  const own = text.split("\n").filter((line) =>
    line.startsWith("rt_web_vitals_") && (/_(sum|count)\{/.test(line) || line.includes('le="2.5"'))
  );
  return [...answers, ...own];
}

const CHROMIUM = "TypeError: no price\n    at price (https://a.example/_a/cart.js?v=1:1:20)\n" +
  "    at https://cdn.example/lib.js?key=secret:3:4\n    at async Promise.all (index 0)";
const FIREFOX = "price@https://a.example/_a/cart.js:1:20\n@https://a.example/_a/rt.js:2:7\n";

async function errors(): Promise<string[]> {
  const lines: string[] = [];
  onRequestError((error, { method, path, route }, { kind, island }) => {
    lines.push(`${kind} ${island} ${method} ${path} ${route}\n${error.stack}`);
  });
  for (const stack of [CHROMIUM, FIREFOX, ""]) {
    const error = { path: "/items/7?a", island: "cart", name: "TypeError", message: "no price", stack };
    lines.push(await sent(ERRORS, "POST", JSON.stringify(error)));
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
  }
  lines.push(await sent(ERRORS, "POST", '{"path":"/"}'));
  return lines;
}

/** A client has no more than 60 beacons in a minute, and it has sent eleven. */
async function many(): Promise<string> {
  const answers = new Map<string, number>();
  for (let count = 0; count < 60; count += 1) {
    const answer = (await sent(VITALS, "POST", '{"path":"/"}')).slice(0, 3);
    answers.set(answer, (answers.get(answer) ?? 0) + 1);
  }
  return [...answers.keys()].join(" ");
}

export async function run(): Promise<string> {
  return [...await vitals(), ...await errors(), await many()].join("\n");
}
