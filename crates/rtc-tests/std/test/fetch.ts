// The answers of a test in place of the servers.

import { HashMap } from "rt:collections";
import { CookieJar, httpClient } from "rt:http";
import { NetError } from "rt:net";
import { expect, mockFetch } from "rt:test";
import { Duration } from "rt:time";

type Answer = (req: Request) => Response | Promise<Response>;

const lines: string[] = [];

async function codeOf(asked: Promise<Response>): Promise<string> {
  try {
    return `no error, ${(await asked).status}`;
  } catch (error) {
    if (error instanceof NetError) {
      return error.code;
    }
    return error instanceof Error ? error.message : "another error";
  }
}

async function patterns(): Promise<void> {
  const says = (text: string): Answer => () => new Response(text);
  const mock = mockFetch(
    new HashMap<string, Answer>([
      ["https://a.test/*", says("any")],
      ["https://a.test/users/*", says("a user")],
      ["DELETE https://a.test/users/*", says("deleted")],
      ["https://a.test/find?q=*", says("found")],
      ["https://b.test", says("the root")],
      ["*.png", says("an image")],
      ...["log", "map", "cat", "dog"].flatMap((word): [string, Answer][] => [
        [`https://a.test/${word}*`, says("more text")],
        [`GET https://a.test/${word.slice(0, 2)}*`, says("less text")],
      ]),
    ]),
  );
  const client = httpClient({ baseUrl: "https://a.test/" });
  for (const url of ["x/y", "users/1?a=b", "find?q=1&r=2", "find", "https://b.test/?z", "http://c.test/d/e.png", "logs", "maps", "cats", "dogs"]) {
    lines.push(`${url}: ${await (await client.get(url)).text()}`);
  }
  lines.push(await (await client.delete("users/1")).text());
  lines.push(await codeOf(client.get("https://b.test/other")));
  expect(mock.calls).toHaveLength(12);
  mock.restore();
}

async function requests(): Promise<void> {
  const mock = mockFetch(
    new HashMap<string, Answer>([
      ["POST https://a.test/echo", async (req) => Response.json({ got: await req.text() }, { status: 201 })],
      ["https://a.test/old", () => Response.redirect("https://a.test/new", 303)],
      ["https://a.test/new", (req) => new Response(`${req.method} ${req.headers.get("cookie") ?? "none"}`)],
      ["https://a.test/login", () => new Response(null, { status: 204, headers: [["set-cookie", "s=1"]] })],
    ]),
  );
  const client = httpClient({ baseUrl: "https://a.test", jar: new CookieJar() });
  const made = await client.post("echo", { json: { n: 1 } });
  lines.push(`${made.status} ${await made.text()}`);
  expect(await mock.calls[0]?.json()).toEqual({ n: 1 });
  expect((await client.get("login")).status).toBe(204);
  const moved = await client.post("old", { body: "x" });
  lines.push(`${moved.redirected} ${moved.url} ${await moved.text()}`);
  lines.push(mock.calls.map((call) => `${call.method} ${call.url}`).join(", "));
  mock.restore();
}

async function failures(): Promise<void> {
  let turn = 0;
  const mock = mockFetch(
    new HashMap<string, Answer>([
      ["https://a.test/cut", () => Response.error()],
      ["https://a.test/later", () => new Response(null, { status: (turn += 1) < 3 ? 503 : 200 })],
      ["https://a.test/slow", () => new Promise<Response>(() => {})],
      ["https://a.test/throws", () => {
        throw new Error("of the route");
      }],
    ]),
  );
  const client = httpClient({
    baseUrl: "https://a.test",
    retry: { attempts: 3, base: Duration.millis(1), jitter: false },
  });
  lines.push(await codeOf(client.get("cut")));
  lines.push(await codeOf(client.get("later")));
  lines.push(await codeOf(client.get("slow", { timeout: Duration.millis(5) })));
  lines.push(await codeOf(client.get("slow", { signal: AbortSignal.abort(new Error("before")) })));
  const over = new AbortController();
  setTimeout(() => over.abort(new Error("during")), 1);
  lines.push(await codeOf(client.get("slow", { signal: over.signal })));
  lines.push(await codeOf(client.get("throws")));
  lines.push(`${mock.calls.length} calls`);
  expect(() => mockFetch(new HashMap())).toThrow("already");
  mock.restore();
  expect(() => mockFetch(new HashMap<string, Answer>([["/users", () => new Response()]]))).toThrow("a whole URL");
}

async function global(): Promise<void> {
  const mock = mockFetch(
    new HashMap<string, Answer>([
      ["POST https://a.test/echo", async (req) => Response.json([...await req.bytes()], { status: 201 })],
      ["https://a.test/old", () => Response.redirect("https://a.test/new", 303)],
      ["https://a.test/new", (req) => new Response(`${req.method} ${req.headers.get("cookie") ?? "none"}`)],
      ["https://a.test/login", () => new Response(null, { status: 204, headers: [["set-cookie", "s=1"]] })],
      ["https://a.test/cut", () => Response.error()],
      ["https://a.test/slow", () => new Promise<Response>(() => {})],
    ]),
  );
  const made = await fetch("https://a.test/echo", { method: "POST", body: new Uint8Array([0, 255]) });
  lines.push(`${made.status} ${made.url} ${await made.text()}`);
  const jar = new CookieJar();
  lines.push(`${(await fetch(new URL("https://a.test/login"), { jar })).status}`);
  const moved = await fetch(new Request("https://a.test/old", { method: "POST", body: "x" }), { jar });
  lines.push(`${moved.redirected} ${moved.url} ${await moved.text()}`);
  lines.push(await (await fetch("https://a.test/new")).text());
  try {
    await fetch("https://a.test/cut");
  } catch (error) {
    const cause = error instanceof TypeError ? error.cause : undefined;
    const isKnown = error instanceof TypeError && cause instanceof Error;
    lines.push(isKnown ? `${error.code} ${cause.code}` : "another error");
  }
  const over = new AbortController();
  setTimeout(() => over.abort(new Error("during")), 1);
  lines.push(await codeOf(fetch("https://a.test/slow", { signal: over.signal })));
  lines.push(await codeOf(fetch("https://b.test/")));
  lines.push(mock.calls.map((call) => `${call.method} ${call.url}`).join(", "));
  mock.restore();
}

export async function run(): Promise<string> {
  await patterns();
  await requests();
  await failures();
  await global();
  return lines.join("\n");
}
