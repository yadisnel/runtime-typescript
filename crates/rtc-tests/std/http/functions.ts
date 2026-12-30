// The queries and the actions that a page calls (044 FR-004, FR-005, FR-006, FR-008), as a client that somebody made calls
// them: the method, the token, the input and the output of each request, and what each answer says.
// @filename: a.server.ts
import { HashMap } from "rt:collections";
import { action, type AnyQuery, type Ctx, FnError, HttpError, invalidate, query, redirect } from "rt:http";
import { Duration } from "rt:time";
import type { Email, MinLength } from "rt:validate";

interface Person {
  name: string & MinLength<2>;
  email: Email;
  age?: i32;
}

export const seen: string[] = [];

export const count = query((_: Ctx, id: i32) => id + 1);
export const list = query(async (_, { from }: { from: string }) => [`${from}1`, `${from}2`], {
  cache: Duration.minutes(2),
});
export const nothing = query((_: Ctx) => {}, { cache: "no-store" });
export const moved = query((_: Ctx): string => redirect("/login"));

export const save = action((_, person: Person) => {
  seen.push(`save ${person.name} ${person.age ?? "-"}`);
  return { id: 7, person };
}, { invalidates: [count] });
export const like = action((ctx, id: i32) => {
  seen.push(`like ${id}`);
  if (id < 0) {
    throw new FnError(409, "ERR_LIKED", "You like it already", {
      fields: new HashMap([["id", ["is of another"]]]),
      headers: [["x-own", "1"]],
    });
  }
  if (id === 0) {
    throw new HttpError(503, "the disk is full");
  }
  invalidate(ctx, list);
}, { csrf: false });
export const leave = action((_: Ctx): void => redirect("/bye?a=1"), { invalidates: "page" });
export const away = action((_: Ctx): void => redirect("https://b.example/", 307, { hosts: ["b.example"] }));
export const fail = action((_: Ctx): void => {
  throw new Error("a secret");
});
export const recent: AnyQuery = query((_: Ctx) => "recent", { invalidatedBy: [save, like] });

// @filename: main.ts
import { Ctx, csrfToken, query } from "rt:http";
import { withFunctions } from "rt:http/functions";
import { away, count, fail, leave, like, list, moved, nothing, recent, save, seen } from "./a.server.ts";

const TOKEN = "A".repeat(43);
const HOST = "https://a.example";

const app = withFunctions([
  { name: "count", label: "a.server.ts#count", of: count },
  { name: "list", label: "a.server.ts#list", of: list },
  { name: "nothing", label: "a.server.ts#nothing", of: nothing },
  { name: "moved", label: "a.server.ts#moved", of: moved },
  { name: "save", label: "a.server.ts#save", of: save },
  { name: "like", label: "a.server.ts#like", of: like },
  { name: "leave", label: "a.server.ts#leave", of: leave },
  { name: "away", label: "a.server.ts#away", of: away },
  { name: "fail", label: "a.server.ts#fail", of: fail },
  { name: "recent", label: "a.server.ts#recent", of: recent },
], {
  fetch: (req) => new Response(`page ${new URL(req.url).pathname}`),
  around: async (ctx, inner) => {
    ctx.header("x-around", "1");
    return await inner();
  },
});

// The compiler writes the code of the inputs and the outputs for an application.
export default app;

const SHOWN = [
  "content-type",
  "cache-control",
  "location",
  "allow",
  "x-own",
  "x-rt-reload",
  "x-rt-redirect",
  "x-rt-invalidate",
];

async function asked(path: string, init: RequestInit = {}): Promise<Response> {
  const ctx = Ctx.of(new Request(HOST + path, init), {});
  const answer = await app.fetch(ctx.req, ctx);
  const text = await answer.text();
  return new Response(text === "" ? null : text, { status: answer.status, headers: ctx.answered(answer) });
}

async function shown(path: string, init: RequestInit = {}): Promise<string> {
  const method = init.method ?? "GET";
  try {
    const answer = await asked(path, init);
    const headers = SHOWN.map((name) => [name, answer.headers.get(name)]).filter(([, value]) => value !== null);
    const text = headers.map(([name, value]) => `${name}=${value}`).join(" ");
    return `${method} ${path} ${answer.status} ${text} ${await answer.text()}`;
  } catch (error) {
    return `${method} ${path} threw ${error instanceof Error ? `${error.name} ${error.message}` : "another"}`;
  }
}

/** A request of the client runtime, with its token. */
function sent(body: string, headers: [string, string][] = []): RequestInit {
  const own: [string, string][] = [
    ["content-type", "application/json"],
    ["accept", "application/json"],
    ["cookie", `__Host-rt-csrf=${TOKEN}`],
    ["x-rt-csrf", TOKEN],
    ["origin", HOST],
  ];
  const names = headers.map(([name]) => name);
  return { method: "POST", body, headers: [...own.filter(([name]) => !names.includes(name)), ...headers] };
}

/** A form that a browser without JavaScript sends. */
function form(body: string, headers: [string, string][] = []): RequestInit {
  const own: [string, string][] = [
    ["content-type", "application/x-www-form-urlencoded"],
    ["accept", "text/html,application/xhtml+xml"],
    ["x-rt-csrf", ""],
    ["referer", `${HOST}/people?page=2`],
  ];
  const names = headers.map(([name]) => name);
  return sent(body, [...own.filter(([name]) => !names.includes(name)), ...headers]);
}

const input = (value: unknown): string => encodeURIComponent(JSON.stringify(value) ?? "");

async function queries(): Promise<string[]> {
  const first = await asked(`/_rt/fn/count?i=${input(1)}`);
  const tag = first.headers.get("etag") ?? "";
  const known = (header: string): RequestInit => ({ headers: [["if-none-match", header]] });
  const other = await asked(`/_rt/fn/count?i=${input(2)}`);
  return [
    `${tag.length} ${tag === other.headers.get("etag")}`,
    await shown("/other"),
    await shown("/_rt/fn"),
    await shown("/_rt/fnx"),
    await shown("/_rt/fn/gone"),
    await shown(`/_rt/fn/count?i=${input(1)}`),
    await shown(`/_rt/fn/count?i=${input(1)}`, known(tag)),
    await shown(`/_rt/fn/count?i=${input(1)}`, known(`"x", W/${tag}`)),
    await shown(`/_rt/fn/count?i=${input(1)}`, known("\"x\"")),
    await shown(`/_rt/fn/list?i=${input({ from: "ñ" })}`),
    await shown("/_rt/fn/list", { method: "POST", body: "{\"from\":\"b\"}", headers: [["content-type", "application/json; charset=utf-8"]] }),
    await shown("/_rt/fn/list", { method: "POST", body: "{\"from\":\"b\"}" }),
    await shown("/_rt/fn/nothing"),
    await shown("/_rt/fn/moved"),
    await shown("/_rt/fn/count"),
    await shown(`/_rt/fn/count?i=${input(1.5)}`),
    await shown("/_rt/fn/count?i=%7B"),
    await shown(`/_rt/fn/list?i=${input({ from: 1, "a/b": 2 })}`),
    await shown("/_rt/fn/count", { method: "PUT" }),
  ];
}

const ANA = "{\"name\":\"Ana\",\"email\":\"ana@a.example\",\"age\":30}";

async function actions(): Promise<string[]> {
  return [
    await shown("/_rt/fn/save"),
    await shown("/_rt/fn/save", sent(ANA)),
    await shown("/_rt/fn/save", sent("{\"name\":\"A\",\"email\":\"a\"}")),
    await shown("/_rt/fn/save", sent("[")),
    await shown("/_rt/fn/save", sent(ANA, [["content-type", "text/plain"]])),
    await shown("/_rt/fn/like", { method: "POST", body: "4", headers: [["content-type", "application/json"]] }),
    await shown("/_rt/fn/like", sent("-1")),
    await shown("/_rt/fn/like", sent("0")),
    await shown("/_rt/fn/like", sent("id=1", [["content-type", "application/x-www-form-urlencoded"]])),
    await shown("/_rt/fn/leave", sent("")),
    await shown("/_rt/fn/away", sent("")),
    await shown("/_rt/fn/fail", sent("")),
  ];
}

async function forms(): Promise<string[]> {
  const fields = "name=Ana&email=ana%40a.example&age=30&rt-csrf=";
  const data = new FormData();
  data.set("name", "Eva");
  data.set("email", "eva@a.example");
  data.set("rt-csrf", TOKEN);
  data.set("photo", new Blob(["x"]), "a.png");
  const multipart = new Request(HOST, { method: "POST", body: data });
  const kind = multipart.headers.get("content-type") ?? "";
  return [
    await shown("/_rt/fn/save", form(fields + TOKEN)),
    await shown("/_rt/fn/save", form(await multipart.text(), [["content-type", kind]])),
    await shown("/_rt/fn/save", form(fields + TOKEN, [["referer", "https://b.example/people"]])),
    await shown("/_rt/fn/save", form(fields + TOKEN, [["referer", ""]])),
    await shown("/_rt/fn/leave", form(`rt-csrf=${TOKEN}`)),
    await shown("/_rt/fn/away", form(`rt-csrf=${TOKEN}`)),
    await shown("/_rt/fn/save", form(`name=A&rt-csrf=${TOKEN}`)),
  ];
}

/** The requests that another site makes, and those of a person without the token of the page. */
async function forged(): Promise<string[]> {
  const other = "B".repeat(43);
  const all: RequestInit[] = [
    sent(ANA, [["x-rt-csrf", ""]]),
    sent(ANA, [["x-rt-csrf", other]]),
    sent(ANA, [["x-rt-csrf", TOKEN.slice(1)]]),
    sent(ANA, [["cookie", `__Host-rt-csrf=${other}`]]),
    sent(ANA, [["cookie", "a=b"]]),
    sent(ANA, [["cookie", "__Host-rt-csrf="], ["x-rt-csrf", ""]]),
    sent(ANA, [["cookie", "__Host-rt-csrf=x"], ["x-rt-csrf", "x"]]),
    sent(ANA, [["origin", "https://b.example"]]),
    sent(ANA, [["origin", "https://a.example.b.example"]]),
    sent(ANA, [["origin", "https://a.example:8443"]]),
    sent(ANA, [["origin", "null"]]),
    form("name=Ana&email=ana%40a.example"),
    form(`name=Ana&email=ana%40a.example&rt-csrf=${other}`),
    form(`name=Ana&email=ana%40a.example&rt-csrf=${TOKEN}`, [["origin", "https://b.example"]]),
  ];
  const before = seen.length;
  const answers: string[] = [];
  for (const init of all) {
    answers.push(await shown("/_rt/fn/save", init));
  }
  return [...answers, `${seen.length - before} ran`];
}

/** A request without `Origin`, with what the browser says of the page that makes it. */
async function sites(): Promise<string[]> {
  const without = (site: string): RequestInit => {
    const { headers, ...init } = sent(ANA);
    const own = new Headers(headers);
    own.delete("origin");
    if (site !== "") {
      own.set("sec-fetch-site", site);
    }
    return { ...init, headers: own };
  };
  const statuses: string[] = [];
  for (const site of ["", "same-origin", "same-site", "cross-site", "none"]) {
    statuses.push(`${site || "-"} ${(await asked("/_rt/fn/save", without(site))).status}`);
  }
  return statuses;
}

function tokens(): string[] {
  const without = Ctx.of(new Request(HOST), {});
  const made = csrfToken(without);
  const known = Ctx.of(new Request(HOST, { headers: [["cookie", `__Host-rt-csrf=${TOKEN}`]] }), {});
  const cookie = without.answered(new Response("")).get("set-cookie") ?? "";
  return [
    `${made.length} ${made === csrfToken(without)} ${cookie.replace(made, "…")}`,
    `${csrfToken(known) === TOKEN} ${known.answered(new Response("")).get("set-cookie")}`,
  ];
}

async function calls(): Promise<string[]> {
  const ctx = Ctx.of(new Request(HOST), {});
  let url = "";
  try {
    url = query((_: Ctx) => 1).url;
  } catch (error) {
    url = error instanceof Error ? error.message : "another";
  }
  return [`${await count.call(ctx, 4)} ${(await save.call(ctx, { name: "Li", email: "l@l.example" })).id}`, save.url, url];
}

export async function run(): Promise<string> {
  const parts = [await queries(), await actions(), await forms(), await forged(), await sites(), tokens(), await calls(), seen];
  return parts.map((lines) => lines.join("\n")).join("\n\n");
}
