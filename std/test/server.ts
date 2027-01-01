// The application of the project in the process of its tests: the requests go to it without a socket.

import { environment, replaceEnvironment } from "../cli/process.ts";
import type { HashMap } from "../collections/structures/hashmap.ts";
import { error as report } from "../lang/console.ts";
import { isClientLeft } from "../web/left.ts";
import type { Application } from "../web/serve.ts";
import { Served } from "../web/served.ts";
import { unattended } from "../web/unattended.ts";
import { answerOf } from "./answers.ts";
import { serverError } from "./errors.ts";
import { onClose } from "./mocks.ts";
import { testTime, testWait } from "./native.ts";
import { Parts } from "./parts.ts";
import { isInTest } from "./report.ts";

/** Where the routes are when nobody says another folder. */
const ROUTES = "src/routes";
/** The nanoseconds that the requests and the tasks have to end when the server closes. */
const PATIENCE = 3e9;
/** Those that a server that its test left open has: less than what `rt test` gives to close. */
const LEAVING = 4e9;
/** Those of the source of a body that nobody reads any more. Many wait for something that never comes. */
const PARTING = 1e8;
/** The milliseconds between two looks at them. */
const STEP: i64 = 2;
/** What a path without a host is relative to. */
const ORIGIN = "http://localhost";

type DatabaseKind = "memory" | "docker";

/** Undoes something when the server closes. */
type Close = () => void | Promise<void>;

/** The application that `rt test` found in the project. */
interface HostedApplication {
  /** The application with the routes whose files are in `folder`. */
  readonly open: (folder: string) => Application;
  /** Runs the hooks of `onStart`, and those of `onStop`. */
  readonly start: () => Promise<void>;
  /** It waits for no task after `over`. */
  readonly stop: (over: Promise<void>) => Promise<void>;
}

interface Hosted {
  application: HostedApplication | undefined;
  /** What opens each kind of database for `sql`, when a test names it. */
  readonly databases: Map<DatabaseKind, () => Promise<Close>>;
}

/** What the program of the tests has. The modules that `rt test` adds to it fill it before the first test. */
export const hosted: Hosted = { application: undefined, databases: new Map() };

/** The routes, the environment and the database of a server for the tests. */
export interface TestServerOptions {
  /** The folder of the route files that answer, from that of the project: by default `src/routes`. */
  routes?: string;
  /** The variables that the environment has besides its own until the server closes. */
  env?: HashMap<string, string>;
  /** The database of `sql` until the server closes, with the migrations of the project. */
  database?: DatabaseKind;
}

/** Waits for `work`, which may fail, but not after the time `end`. Gives whether it has ended. */
export async function endsBefore(end: number, work: Promise<unknown>): Promise<boolean> {
  let isOver = false;
  const wait = async (): Promise<void> => {
    await Promise.allSettled([work]);
    isOver = true;
  };
  unattended(wait());
  await testWait(0);
  // The test may have stopped the other clock.
  while (!isOver && testTime() < end) {
    await testWait(STEP);
  }
  return isOver;
}

/** A request that the application has. */
interface Asked {
  readonly served: Served;
  /** The parts of its page. */
  readonly parts: Parts;
  readonly answer: Promise<Response>;
}

/** What a server has open, from the call of `testServer` until everything is as before. */
class Opening {
  readonly #steps: Close[] = [];
  server: TestServer | undefined = undefined;
  /** When it stops waiting for the requests and the tasks. */
  end: number = 0;

  /** Runs `step` when it closes, before those that were there. */
  add(step: Close): void {
    this.#steps.push(step);
  }

  /** Runs the steps that nobody has begun, and throws what the first that failed threw. */
  async close(): Promise<void> {
    let failed: { readonly error: unknown } | undefined;
    for (let step = this.#steps.pop(); step !== undefined; step = this.#steps.pop()) {
      try {
        await step();
      } catch (error) {
        failed ??= { error };
      }
    }
    if (opening === this) {
      opening = undefined;
    }
    if (failed !== undefined) {
      throw failed.error;
    }
  }

  /** Closes it when its test has ended. What does not end stays behind, so that the next test has its server. */
  async leave(): Promise<void> {
    const { server } = this;
    if (server === undefined || !server.isClosing$) {
      const closing = server === undefined ? this.close() : server.close();
      if (await endsBefore(testTime() + LEAVING, closing)) {
        await closing;
        return;
      }
    } else if (await endsBefore(testTime() + LEAVING, server.close())) {
      // The test has its error.
      return;
    }
    await this.close();
    throw serverError("what `onStop` runs has not ended, and the server has closed without it");
  }
}

let opening: Opening | undefined;

/** The server that a test has open. */
export function openServer(): TestServer | undefined {
  return opening?.server;
}

function replaceVariables(given: HashMap<string, string>): Close {
  const before = environment();
  replaceEnvironment(new Map([...before, ...given]));
  return () => replaceEnvironment(before);
}

async function openDatabase(kind: DatabaseKind): Promise<Close> {
  const open = hosted.databases.get(kind);
  if (open === undefined) {
    throw serverError(`no test of the project names the database ${JSON.stringify(kind)}`);
  }
  return await open();
}

/**
 * The application of the project, open for the requests of a test.
 * @example
 * ```ts
 * async function statusOf(server: TestServer, path: string): Promise<number> {
 *   return (await server.fetch(path)).status;
 * }
 * ```
 */
export class TestServer {
  readonly #application: Application;
  readonly #opening: Opening;
  /** The requests, which may go on after their answers. */
  readonly #requests: Asked[] = [];
  #closing: Promise<void> | undefined = undefined;

  constructor(application: Application, opening: Opening) {
    this.#application = application;
    this.#opening = opening;
  }

  /** @internal */
  get isClosing$(): boolean {
    return this.#closing !== undefined;
  }

  /** The answer of the application to a request to `path`, which may be a whole URL for the routes of a host. */
  async fetch(path: string, init: RequestInit = {}): Promise<Response> {
    if (this.isClosing$) {
      throw serverError("the server of the test is closed");
    }
    const url = new URL(path, ORIGIN);
    const request = new Request(url, init);
    if (!request.headers.has("host")) {
      request.headers.set("host", url.host);
    }
    const served = new Served(0);
    const parts = new Parts();
    served.onPart = (content): void => parts.add(content);
    const answer = answerOf(this.#application, request, served);
    this.#requests.push({ served, parts, answer });
    return await answer;
  }

  /**
   * Waits three seconds at most for the requests without an answer, for the parts of the pages, for what the requests
   * left with `waitUntil` and for the runs of the tasks, which are not tried again. It ends the answers that nobody has
   * read whole, runs the hooks of `onStop` and puts back the environment and the database.
   */
  close(): Promise<void> {
    this.#closing ??= this.#close();
    return this.#closing;
  }

  async #close(): Promise<void> {
    const end = testTime() + PATIENCE;
    this.#opening.end = end;
    // The client of a request may have gone before its answer, as a browser that opens another page.
    await this.#endsOrLeaves(this.#requests, end, answered);
    const pages = this.#requests.filter(({ parts }) => parts.hasSome());
    await this.#endsOrLeaves(pages, end, ({ parts }) => parts.allEnded());
    await endsBefore(
      testTime() + PARTING,
      Promise.all(this.#requests.map(({ served }) => cut(served))),
    );
    await this.#endsOrLeaves(this.#requests, end, ({ served }) => served.rest());
    await this.#opening.close();
  }

  /** Waits for `work` of the requests; those of one that is late learn that their client has left. */
  async #endsOrLeaves(
    requests: readonly Asked[],
    end: number,
    work: (request: Asked) => Promise<void>,
  ): Promise<void> {
    if (requests.length > 0 && !await endsBefore(end, Promise.all(requests.map(work)))) {
      requests.forEach(({ served }) => served.abandon());
      await testWait(STEP);
    }
  }
}

/** Waits for the answer of a request. Who made it has its error. */
async function answered({ answer }: Asked): Promise<void> {
  await Promise.allSettled([answer]);
}

/** Ends the body of an answer that nobody has read whole, and tells of an error of its source other than that end. */
async function cut(served: Served): Promise<void> {
  try {
    await served.cut?.();
  } catch (error) {
    if (!isClientLeft(error)) {
      report(error);
    }
  }
}

/**
 * Opens the application of the project in this process. One server at a time is open.
 * @example
 * ```ts
 * async function home(): Promise<string> {
 *   const server = await testServer({ database: "memory" });
 *   const answer = await server.fetch("/");
 *   await server.close();
 *   return await answer.text();
 * }
 * ```
 */
export async function testServer(options: TestServerOptions = {}): Promise<TestServer> {
  const { application } = hosted;
  if (application === undefined) {
    throw serverError("the project has no route files and no application in src/main.ts");
  }
  if (opening !== undefined) {
    throw serverError("the server of another test is open: close it first");
  }
  const served = application.open((options.routes ?? ROUTES).replace(/\/+$/, ""));
  const own = new Opening();
  opening = own;
  if (isInTest()) {
    onClose(async () => await own.leave());
  }
  try {
    if (options.env !== undefined) {
      own.add(replaceVariables(options.env));
    }
    if (options.database !== undefined) {
      own.add(await openDatabase(options.database));
    }
    await application.start();
    own.add(async () => await stopped(application, own));
  } catch (error) {
    await own.close();
    throw error;
  }
  if (opening !== own) {
    await own.close();
    throw serverError("the test that opened the server has ended");
  }
  const server = new TestServer(served, own);
  own.server = server;
  return server;
}

/** Runs the hooks of `onStop`, which wait for the runs of the tasks for as long as the requests do. */
async function stopped(application: HostedApplication, own: Opening): Promise<void> {
  const { promise: over, resolve } = Promise.withResolvers<void>();
  const stopping = application.stop(over);
  await endsBefore(own.end, stopping);
  resolve();
  await stopping;
}
