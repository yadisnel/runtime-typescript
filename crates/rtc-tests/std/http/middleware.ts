// The middleware of a folder: what each step adds to the state, and the order in which they run (033 FR-007).
import { Ctx, type Middleware, middleware } from "rt:http";
import { through } from "rt:web/middleware";

interface User {
  readonly name: string;
  readonly age: number;
}

const seen: string[] = [];

const user = middleware<object, { user: User; hits: number }>(async (ctx, next) => {
  seen.push("user in");
  ctx.set("user", { name: ctx.req.headers.get("x-name") ?? "nobody", age: 30 });
  ctx.set("hits", 2.5);
  const answer = await next();
  seen.push(`user out ${answer.status}`);
  return answer;
});

const roles: Middleware<{ user: User }, { roles: string[] }> = middleware((ctx, next) => {
  seen.push(`roles of ${ctx.state.user.name}`);
  if (ctx.get("user").name === "nobody") {
    return new Response("who are you?", { status: 401 });
  }
  ctx.set("roles", ["reader", "writer"]);
  ctx.header("x-roles", "2");
  return next();
});

const twice = middleware(async (_, next) => {
  await next();
  return next();
});

/** A step that adds what no other one does, in a list. */
const pages = middleware<object, { page: number }>((ctx, next) => {
  ctx.set("page", 7);
  return next();
});

const caught = middleware(async (_, next) => {
  try {
    return await next();
  } catch (error) {
    return new Response(error instanceof Error ? error.message : "another", { status: 500 });
  }
});

function asked(name?: string): Ctx {
  return Ctx.of(new Request("http://a.example/", { headers: name === undefined ? [] : [["x-name", name]] }), {});
}

async function answered(name?: string): Promise<string> {
  const ctx = asked(name);
  const answer = await through(ctx, user, (inner) =>
    through(inner, roles, async ({ state }) => {
      seen.push("handler");
      return new Response(`${state.user.name} ${state.user.age + state.hits} ${state.roles.join("+")}`);
    }));
  return `${answer.status} ${await answer.text()} ${ctx.answered(answer).get("x-roles")}`;
}

export async function run(): Promise<string> {
  const out = [await answered("Ana"), await answered()];
  const again = await through(asked(), caught, (ctx) => through(ctx, twice, async () => new Response("one")));
  out.push(await again.text());
  const listed = await through(asked(), [user, pages], async () => new Response("after a list"));
  out.push(await listed.text());
  const failed = await through(asked(), caught, () => {
    throw new Error("the handler failed");
  });
  out.push(await failed.text());
  return [...out, ...seen].join("\n");
}
