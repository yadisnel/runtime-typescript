// The answers of a test to the requests of its program.

import type { HashMap } from "../collections/structures/hashmap.ts";
import type { Outgoing } from "../http/client/exchange.ts";
import { replaceServers } from "../http/replaced.ts";
import { retyped } from "../lang/native.ts";
import type { Uint8Array as Octets } from "../lang/typed_arrays.ts";
import { failure, type Incoming, type Outgoing as Fetched } from "../web/fetch.ts";
import { replaced } from "../web/replaced.ts";
import type { Response as Answer } from "../web/response.ts";
import { onEnd } from "./mocks.ts";

/** Answers a request in place of its server. */
type RouteAnswer = (req: Request) => Response | Promise<Response>;

interface Route {
  /** The only method that it answers, or `""` for all. */
  readonly method: string;
  readonly url: RegExp;
  /** Whether the pattern says the query too. */
  readonly hasQuery: boolean;
  /** How much of the pattern is text besides the method: the route with the most goes first. */
  readonly weight: number;
  readonly answer: RouteAnswer;
}

const WITH_METHOD = /^([A-Z]+) +(.*)$/;
const START = /^(\*|https?:\/\/)/;

let running: MockFetch | null = null;

function routeOf(pattern: string, answer: RouteAnswer): Route {
  const [, method = "", rest = pattern] = WITH_METHOD.exec(pattern) ?? [];
  if (!START.test(rest)) {
    throw new TypeError(
      `the route ${JSON.stringify(pattern)} of mockFetch needs a whole URL, as https://example.com/users/*`,
    );
  }
  // A URL without `*` is compared in the form that a request gives it.
  const url = rest.includes("*") ? rest : new URL(rest).href;
  const parts = url.split("*");
  return {
    method,
    url: new RegExp(`^${parts.map((part) => RegExp.escape(part)).join(".*")}$`, "s"),
    hasQuery: url.includes("?"),
    weight: parts.join("").length,
    answer,
  };
}

/** Which of two routes goes first: the one with the most text, and between two with the same, the one with a method. */
function byWeight(a: Route, b: Route): number {
  return b.weight - a.weight || Number(a.method === "") - Number(b.method === "");
}

/**
 * The answers of a test, and the requests that came.
 * @example
 * ```ts
 * import { HashMap } from "rt:collections";
 * test("one request", async () => {
 *   const answers: MockFetch = mockFetch(new HashMap([["GET https://example.com/", () => new Response("hi")]]));
 *   await fetch("https://example.com/");
 *   expect(answers.calls.length).toBe(1);
 * });
 * ```
 */
export class MockFetch {
  /** The requests in the order that they came, also those that no route answers. */
  readonly calls: Request[] = [];
  readonly #routes: readonly Route[];
  readonly #problems: string[] = [];

  constructor(routes: HashMap<string, RouteAnswer>) {
    const read = [...routes.entries()].map(([pattern, answer]) => routeOf(pattern, answer));
    this.#routes = read.sort(byWeight);
    replaceServers((request) => this.#answered(request));
    replaced.transport = { send: (request) => this.#fetched(request) };
  }

  /** Lets the requests go to their servers again, before the test ends. */
  restore(): void {
    if (running === this) {
      running = null;
      replaceServers(null);
      replaced.transport = undefined;
    }
  }

  /** Ends the answers of the test, and gives the requests that had none. */
  end$(): string[] {
    this.restore();
    return this.#problems;
  }

  /** The answer to a request of a client of `rt:http`. */
  #answered({ method, url, headers, body }: Outgoing): Promise<Response> {
    const given = body === null ? null : body.asUint8Array().slice();
    return this.#routed(new Request(url.href, { method, headers, body: given }));
  }

  /** The answer to a request of `fetch`. */
  async #fetched({ method, url, headers, body }: Fetched): Promise<Incoming> {
    const given = body.isPresent
      ? retyped<Octets, Uint8Array<ArrayBuffer>>(await body.bytes())
      : null;
    const request = new Request(url.href, { method, headers: [...headers], body: given });
    const answer = retyped<Response, Answer>(await this.#routed(request));
    if (answer.type === "error") {
      const cut = new Error("request ECONNRESET");
      cut.code = "ECONNRESET";
      throw failure(cut.message, cut);
    }
    const { status, statusText } = answer;
    return { status, statusText, headers: answer.headers, body: answer.body };
  }

  async #routed(request: Request): Promise<Response> {
    const { method } = request;
    const { href, origin, pathname, search } = new URL(request.url);
    this.calls.push(request.clone());
    const plain = `${origin}${pathname}`;
    const route = this.#routes.find((one) =>
      (one.method === "" || one.method === method) &&
      one.url.test(one.hasQuery ? `${plain}${search}` : plain));
    if (route === undefined) {
      const problem = `mockFetch has no route for ${method} ${href}`;
      this.#problems.push(problem);
      throw new Error(problem);
    }
    return await route.answer(request);
  }
}

/**
 * Answers the requests of the test that runs with `routes`. They go to their servers again when the test ends.
 * @example
 * ```ts
 * import { HashMap } from "rt:collections";
 * test("a request", async () => {
 *   mockFetch(new HashMap([["GET https://api.example.com/users", () => Response.json(["Ada"])]]));
 *   const answer = await fetch("https://api.example.com/users");
 *   expect(answer.status).toBe(200);
 * });
 * ```
 */
export function mockFetch(routes: HashMap<string, RouteAnswer>): MockFetch {
  if (running !== null) {
    throw new Error("the requests of this test have their answers already");
  }
  const mock = new MockFetch(routes);
  running = mock;
  onEnd(() => mock.end$());
  return mock;
}
