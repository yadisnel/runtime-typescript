// The application of the project in the process of its tests: the requests go to it without a socket.

import { environment, replaceEnvironment } from "../cli/process.ts";
import type { HashMap } from "../collections/structures/hashmap.ts";
import type { Application } from "../web/serve.ts";
import type { Served } from "../web/served.ts";
import { unattended } from "../web/unattended.ts";
import { answerOf } from "./answers.ts";
import { serverError } from "./errors.ts";
import { onClose } from "./mocks.ts";
import { testTime, testWait } from "./native.ts";
import { isInTest } from "./report.ts";

/** Where the routes are when nobody says another folder. */
const ROUTES = "src/routes";
/** The nanoseconds that the pages have to end when the server closes: less than what `rt test` gives to close. */
const PATIENCE = 3e9;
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
  readonly stop: () => Promise<void>;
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

let isOpen = false;
let current: TestServer | undefined;

/** The server that a test has open. */
export function openServer(): TestServer | undefined {
  return current;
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

/** Runs every step, the last one first, and throws what the first that failed threw. */
async function closeAll(steps: readonly Close[]): Promise<void> {
  let failed: { readonly error: unknown } | undefined;
  for (const step of steps.toReversed()) {
    try {
      await step();
    } catch (error) {
      failed ??= { error };
    }
  }
  isOpen = false;
  current = undefined;
  if (failed !== undefined) {
    throw failed.error;
  }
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
  readonly #steps: readonly Close[];
  /** The requests, which may go on after their answers. */
  readonly #requests: Served[] = [];
  #isClosed = false;

  constructor(application: Application, steps: readonly Close[]) {
    this.#application = application;
    this.#steps = steps;
  }

  /** The answer of the application to a request to `path`, which may be a whole URL for the routes of a host. */
  async fetch(path: string, init: RequestInit = {}): Promise<Response> {
    if (this.#isClosed) {
      throw serverError("the server of the test is closed");
    }
    const url = new URL(path, ORIGIN);
    const request = new Request(url, init);
    if (!request.headers.has("host")) {
      request.headers.set("host", url.host);
    }
    const { response, served } = await answerOf(this.#application, request);
    this.#requests.push(served);
    return response;
  }

  /**
   * Waits for what the requests left with `waitUntil` and for the parts of their pages that nobody has read, and puts back
   * the environment and the database. A part that takes more than three seconds learns that its client has left.
   */
  async close(): Promise<void> {
    if (this.#isClosed) {
      return;
    }
    this.#isClosed = true;
    await this.#endPages();
    await Promise.all(this.#requests.map((served) => served.rest()));
    await closeAll(this.#steps);
  }

  async #endPages(): Promise<void> {
    const pages = this.#requests.filter((served) => served.hasParts());
    if (pages.length === 0) {
      return;
    }
    let isOver = false;
    const wait = async (): Promise<void> => {
      await Promise.all(pages.map((served) => served.page()));
      isOver = true;
    };
    unattended(wait());
    const end = testTime() + PATIENCE;
    // The test may have stopped the other clock.
    while (!isOver && testTime() < end) {
      await testWait(STEP);
    }
    if (!isOver) {
      pages.forEach((served) => served.abandon());
      await testWait(STEP);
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
  if (isOpen) {
    throw serverError("the server of another test is open: close it first");
  }
  const served = application.open((options.routes ?? ROUTES).replace(/\/+$/, ""));
  isOpen = true;
  const steps: Close[] = [];
  try {
    if (options.env !== undefined) {
      steps.push(replaceVariables(options.env));
    }
    if (options.database !== undefined) {
      steps.push(await openDatabase(options.database));
    }
    await application.start();
    steps.push(application.stop);
  } catch (error) {
    await closeAll(steps);
    throw error;
  }
  const server = new TestServer(served, steps);
  current = server;
  if (isInTest()) {
    onClose(async () => await server.close());
  }
  return server;
}
