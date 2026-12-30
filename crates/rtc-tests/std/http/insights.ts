// Who is told of an error that nobody catches, and what they know of its request (053 FR-009).
import { Ctx, HttpError, onRequestError } from "rt:http";
import { tell } from "rt:web/insights";
import { called, type Place, routed } from "rt:web/router";

interface Id {
  readonly id: string;
}

const HERE: Place = { route: -1, fixed: ["users"], after: [1], parameter: -1, rest: -1, scope: 0 };
const USERS: Place = { route: -1, fixed: [], after: [], parameter: 2, rest: -1, scope: 0 };
const USER: Place = { route: 0, fixed: [], after: [], parameter: -1, rest: -1, scope: 0 };

const app = routed(
  {
    hosts: [],
    tree: [HERE, USERS, USER],
    routes: [{ pattern: "/users/:id", methods: ["GET"], scope: 0 }],
  },
  async (ctx, _route, _method, values) => {
    if (values.at(0) === "0") {
      throw new RangeError("before the handler");
    }
    const response = await called<Id, object>(ctx, (own) => {
      if (own.params.id === "1") {
        throw new TypeError("in the handler");
      }
      return own.text(own.params.id);
    }, ["id"], values);
    if (values.at(0) === "2") {
      throw new RangeError("after the handler");
    }
    return response;
  },
  (_ctx, _scope, inner) => inner(),
);

async function ask(path: string): Promise<string> {
  const request = new Request(`https://a.example${path}?key=secret`);
  const ctx = Ctx.of(request, {});
  try {
    return await (await app.fetch(request, ctx)).text();
  } catch (error) {
    tell(ctx, error);
    return error instanceof HttpError ? `${error.status}` : "failed";
  }
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  lines.push(await ask("/users/1"));
  onRequestError((error, { method, path, route, traceId }, { kind }) => {
    lines.push(`${kind} ${method} ${path} ${route} [${traceId}] ${error.name}: ${error.message}`);
  });
  onRequestError(async (error) => {
    await Promise.resolve();
    lines.push(`the second one: ${error.message}`);
  });
  for (const path of ["/users/0", "/users/1", "/users/2", "/users/3"]) {
    lines.push(await ask(path));
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
  }
  return lines.join("\n");
}
