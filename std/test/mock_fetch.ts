// The answers of a test to the requests of its program (055 FR-004).

import type { HashMap } from "../collections/structures/hashmap.ts";
import type { Outgoing } from "../http/client/exchange.ts";
import { replaceServers } from "../http/client/replaced.ts";
import { onEnd } from "./mocks.ts";

/** Answers a request in place of its server. */
type RouteAnswer = (req: Request) => Response | Promise<Response>;

interface Route {
  /** The only method that it answers, or `""` for all. */
  readonly method: string;
  readonly url: RegExp;
  /** Whether the pattern says the query too. */
  readonly hasQuery: boolean;
  /** How much of the pattern is text: the route with the most goes first. */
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
    weight: parts.join("").length + (method === "" ? 0 : 1),
    answer,
  };
}

/** The answers of a test, and the requests that came. */
export class MockFetch {
  /** The requests in the order that they came, also those that no route answers. */
  readonly calls: Request[] = [];
  readonly #routes: readonly Route[];
  readonly #problems: string[] = [];

  constructor(routes: HashMap<string, RouteAnswer>) {
    const read = [...routes.entries()].map(([pattern, answer]) => routeOf(pattern, answer));
    this.#routes = read.sort((a, b) => b.weight - a.weight);
    replaceServers((request) => this.#answered(request));
  }

  /** Lets the requests go to their servers again, before the test ends. */
  restore(): void {
    if (running === this) {
      running = null;
      replaceServers(null);
    }
  }

  /** Ends the answers of the test, and gives the requests that had none. */
  end$(): string[] {
    this.restore();
    return this.#problems;
  }

  async #answered({ method, url, headers, body }: Outgoing): Promise<Response> {
    const { href } = url;
    const request = new Request(href, { method, headers, body: body?.toText() ?? null });
    this.calls.push(request.clone());
    const plain = `${url.origin}${url.pathname}`;
    const route = this.#routes.find((one) =>
      (one.method === "" || one.method === method) &&
      one.url.test(one.hasQuery ? `${plain}${url.search}` : plain));
    if (route === undefined) {
      const problem = `mockFetch has no route for ${method} ${href}`;
      this.#problems.push(problem);
      throw new Error(problem);
    }
    return await route.answer(request);
  }
}

/** Answers the requests of the test that runs with `routes`. They go to their servers again when the test ends. */
export function mockFetch(routes: HashMap<string, RouteAnswer>): MockFetch {
  if (running !== null) {
    throw new Error("the requests of this test have their answers already");
  }
  const mock = new MockFetch(routes);
  running = mock;
  onEnd(() => mock.end$());
  return mock;
}
