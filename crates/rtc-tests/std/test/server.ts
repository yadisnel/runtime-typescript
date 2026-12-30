// The application of a project in the process of its tests (055 FR-005), as the module that `rt test` writes gives it.

import { HashMap } from "rt:collections";
import { env } from "rt:config";
import { HttpError, middleware, onStart, onStop } from "rt:http";
import { testServer } from "rt:test";
import {
  called,
  type Ctx,
  host,
  type Host,
  type Place,
  type Route,
  routed,
  served,
  through,
} from "rt:test/hosted";

const lines: string[] = [];

const version = middleware((ctx, next) => {
  ctx.header("x-version", "1");
  return next();
});

const WITHOUT_MEMORY: i32 = 8;

function user(ctx: Ctx<{ id: i32 }>): Response {
  if (ctx.params.id === WITHOUT_MEMORY) {
    const error = new RangeError("The core has no memory");
    error.code = "ERR_OUT_OF_MEMORY";
    throw error;
  }
  if (ctx.params.id > 9) {
    throw new HttpError(404, `There is no user ${ctx.params.id}`);
  }
  return ctx.json({ id: ctx.params.id, host: ctx.headers.get("host") });
}

async function add(ctx: Ctx): Promise<Response> {
  const { name } = await ctx.body<{ name: string }>();
  ctx.waitUntil(Promise.resolve().then(() => {
    lines.push(`later: ${name}`);
  }));
  return ctx.text(`added ${name}`, { status: 201 });
}

function chunks(ctx: Ctx): Response {
  async function* parts(): AsyncGenerator<string> {
    yield "one ";
    yield env.get("RT_NAME") ?? "nothing";
  }
  return ctx.stream(parts());
}

const TREE: readonly Place[] = [
  { route: -1, fixed: ["chunks", "users"], after: [1, 2], parameter: -1, rest: -1, scope: 0 },
  { route: 0, fixed: [], after: [], parameter: -1, rest: -1, scope: 0 },
  { route: 1, fixed: [], after: [], parameter: 3, rest: -1, scope: 0 },
  { route: 2, fixed: [], after: [], parameter: -1, rest: -1, scope: 0 },
];
const HOSTS: readonly Host[] = [];
const ROUTES: readonly Route[] = [
  { pattern: "/chunks", methods: ["GET"], scope: 0 },
  { pattern: "/users", methods: ["POST"], scope: 0 },
  { pattern: "/users/:id", methods: ["GET"], scope: 0 },
];
const FILES = ["src/routes/chunks.ts", "src/routes/users/index.ts", "src/routes/users/[id].ts"];

function within(ctx: Ctx, _scope: number, inner: () => Promise<Response>): Promise<Response> {
  return through(ctx, version, inner);
}

function answer(ctx: Ctx, route: number, _method: string, values: readonly string[]): Promise<Response> {
  switch (route) {
    case 0:
      return through(ctx, version, (inner) => called(inner, chunks, [], values));
    case 1:
      return through(ctx, version, (inner) => called(inner, add, [], values));
    default:
      return through(ctx, version, (inner) => called(inner, user, ["id"], values));
  }
}

async function tell(what: string, asked: Promise<Response>): Promise<void> {
  const response = await asked;
  const { status, headers } = response;
  const told = [headers.get("content-type") ?? "no type", headers.get("x-version") ?? "no version"];
  lines.push(`${what}: ${status} ${told.join(", ")} ${await response.text()}`);
}

async function wrong(what: string, asked: () => Promise<unknown>): Promise<void> {
  try {
    await asked();
    lines.push(`${what}: nothing`);
  } catch (error) {
    lines.push(`${what}: ${error instanceof Error ? `${error.code} ${error.message}` : "?"}`);
  }
}

export async function run(): Promise<string> {
  await wrong("without an application", () => testServer());
  host(
    (folder) => routed({ hosts: HOSTS, tree: served(TREE, FILES, folder), routes: ROUTES }, answer, within),
    [],
  );
  onStart(() => {
    lines.push("start");
  });
  onStop(() => {
    lines.push("stop");
  });

  const server = await testServer({ env: new HashMap<string, string>([["RT_NAME", "two"]]) });
  await tell("a user", server.fetch("/users/7"));
  await tell("of a host", server.fetch("https://api.test/users/7"));
  await tell("no user", server.fetch("/users/10"));
  await tell("no memory", server.fetch(`/users/${WITHOUT_MEMORY}`));
  await tell("no number", server.fetch("/users/x"));
  await tell("no route", server.fetch("/other"));
  await tell("no method", server.fetch("/users/7", { method: "PUT" }));
  await tell("a head", server.fetch("/users/7", { method: "HEAD" }));
  await tell("chunks", server.fetch("/chunks"));
  const json = { "content-type": "application/json" };
  await tell("a new one", server.fetch("/users", { method: "POST", headers: json, body: '{"name":"Ana"}' }));
  await tell("a wrong one", server.fetch("/users", { method: "POST", headers: json, body: "{}" }));
  await wrong("a second server", () => testServer());
  await server.close();
  await server.close();
  await wrong("a closed server", () => server.fetch("/users/7"));
  lines.push(`after it: ${env.get("RT_NAME") ?? "nothing"}`);

  const users = await testServer({ routes: "src/routes/users/" });
  await tell("in the folder", users.fetch("/users/7"));
  await tell("outside it", users.fetch("/chunks"));
  await users.close();
  await wrong("no folder", () => testServer({ routes: "src/routes/pages" }));
  await wrong("no database", () => testServer({ database: "memory" }));
  return lines.join("\n");
}
