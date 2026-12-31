// The routes that a program writes with `route` and `router`: their patterns, their parameters and what goes around them.
import { Ctx, HttpError, middleware, route, router, type Router } from "rt:http";

const seen: string[] = [];

const noted = middleware(async (ctx, next) => {
  seen.push(`in ${ctx.url.pathname}`);
  const answer = await next();
  seen.push(`out ${answer.status}`);
  return answer;
});

const app = router(
  [
    route("/", { GET: () => new Response("home") }),
    route("/users/:id", {
      GET: (ctx) => ctx.text(`user ${ctx.params.id}`),
      DELETE: async (ctx) => ctx.status(204, ctx.params.id === "" ? "none" : undefined),
    }),
    route("/users/new", { GET: (ctx) => ctx.text("a new user") }),
    route<{ year: i32; slug: string }>("/posts/:year/:slug", {
      GET: (ctx) => ctx.text(`${ctx.params.slug} of ${ctx.params.year + 1}`),
    }),
    route("/files/*path", { GET: (ctx) => ctx.text(ctx.params.path.join(" + ")) }),
    route("/echo", { POST: async (ctx) => ctx.text(await ctx.req.text()) }),
    route("/café/:mesa_1", { GET: (ctx) => ctx.text(ctx.params.mesa_1) }),
    route("/fails", {
      GET: () => {
        throw new Error("the handler failed");
      },
    }),
  ],
  { middleware: [noted] },
);

const own = router(
  [route<{ page: i32 }>("/pages/:page", { GET: (ctx) => ctx.json(ctx.params) }), route("/secret", {
    GET: () => {
      throw new HttpError(403, "not for you");
    },
  })],
  {
    notFound: (ctx) => ctx.text(`no ${ctx.url.pathname}`, { status: 404 }),
    onError: (error, ctx) => {
      const status = error instanceof HttpError ? error.status : 500;
      return ctx.text(`${error.message}!`, { status });
    },
  },
);

async function ask(of: Router, line: string, body?: string): Promise<string> {
  const [method = "", path = ""] = line.split(" ");
  const req = new Request(
    `http://a.example${path}`,
    body === undefined ? { method } : { method, body },
  );
  try {
    const answer = await of.fetch(req, Ctx.of(req, {}));
    return `${line}: ${answer.status} ${await answer.text()}`;
  } catch (error) {
    if (error instanceof HttpError) {
      return `${line}: refused ${error.status} ${error.headers.get("allow") ?? "-"}`;
    }
    return `${line}: threw ${error instanceof Error ? error.message : "another"}`;
  }
}

function refused(make: () => unknown): string {
  try {
    make();
    return "right";
  } catch (error) {
    return error instanceof TypeError ? `${error.code}: ${error.message}` : "another";
  }
}

/** A pattern that the compiler does not know. */
function said(pattern: string): string {
  return refused(() => route(pattern, {}));
}

const WRONG = [
  "users",
  "",
  "/users/",
  "/a//b",
  "/../a",
  "/:",
  "/:1st",
  "/:a-b",
  "/*rest/more",
  "/v:id",
  "/:id/x/:id",
  "/a?b",
  "/a%20b",
  "/_rt/health",
];
const RIGHT = ["/", "/a.b/c-d", "/:id/:other", "/*rest", "/_runtime", "/ñandú/:año"];

function twice(one: string, other: string): string {
  return refused(() => router([route(one, {}), route("/c", {}), route(other, {})]));
}

export async function run(): Promise<string> {
  const out: string[] = [];
  const lines = [
    "GET /",
    "HEAD /",
    "GET /users/7",
    "GET /users/new",
    "DELETE /users/7",
    "POST /users/7",
  ];
  lines.push(
    "OPTIONS /users/7",
    "GET /posts/2026/hi",
    "GET /posts/new/hi",
    "GET /files/a/b%2Fc",
    "GET /files",
  );
  lines.push("GET /caf%C3%A9/2", "GET /nowhere", "GET /fails");
  for (const line of lines) {
    out.push(await ask(app, line));
  }
  out.push(await ask(app, "POST /echo", "a body"));
  out.push(`${seen.length} ${seen.slice(0, 4).join(", ")} … ${seen.slice(-5).join(", ")}`);
  for (const line of [
    "GET /pages/3",
    "GET /pages/x",
    "GET /other",
    "PUT /pages/3",
    "GET /secret",
  ]) {
    out.push(await ask(own, line));
  }
  out.push(...WRONG.map(said), ...RIGHT.map(said));
  out.push(
    twice("/a/:id", "/a/:name"),
    twice("/*a", "/*b"),
    twice("/a", "/a"),
    twice("/a/:id", "/a/*rest"),
  );
  return out.join("\n");
}
