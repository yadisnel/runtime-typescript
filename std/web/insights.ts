// What a program does with the errors that nobody catches, as sending them to a tracker. The server calls it
// once the error has gone to the log and the client has its answer.
import { Call } from "../lang/calls.ts";
import { error as report } from "../lang/console.ts";
import { detached } from "../lang/native.ts";
import type { Ctx } from "./context.ts";
import { requestModule } from "./native.ts";

/** The operation that waits for the next error of a promise that nobody awaits (`crates/rt-std-http/src/request.rs`). */
const STRAY: i64 = 23;
/** What the stack of an error has before its first frame. */
const FRAME = "\n    at ";

/** What was running when the error came. */
export type HandlerKind = "page" | "endpoint" | "function" | "middleware" | "island";

/** What an observer knows of the request: nothing that its client wrote besides its path. */
export interface FailedRequest {
  readonly method: string;
  /** The path of its URL, without the query. */
  readonly path: string;
  /** The pattern of its route, as `/users/:id`; empty when none of them is its own. */
  readonly route: string;
  readonly traceId: string;
}

/** An error and its request, for the reporter of the library. */
export interface Failure {
  readonly error: Error;
  readonly request: FailedRequest;
  readonly kind: HandlerKind;
  /** The island that the error came from, when it is one of the browser. */
  readonly island?: string;
  /** The address of the client. */
  readonly ip: string;
}

type Observer = (failure: Failure) => void | Promise<void>;

const observers: Observer[] = [];
/** Whether something waits for the errors of nobody, which it does for as long as the program runs. */
let isFollowing = false;

/** An error that the program gets by its stack, which begins with its name and its message. */
export class StackError extends Error {
  readonly #stack: string;

  constructor(stack: string) {
    const end = stack.indexOf(FRAME);
    const title = end === -1 ? stack : stack.slice(0, end);
    const at = title.indexOf(": ");
    super(at === -1 ? "" : title.slice(at + 2));
    this.name = at === -1 ? title : title.slice(0, at);
    this.#stack = stack;
  }

  override get stack(): string {
    return this.#stack;
  }
}

/** Waits for an error of a promise that nobody awaits, which may be of a request or of none. */
async function stray(): Promise<Failure> {
  const call = new Call(requestModule(), STRAY);
  await call.start();
  const [stack = "", method = "", url = "", ip = "", route = "", traceId = ""] = call.texts();
  call.end();
  const path = url === "" ? "" : new URL(url).pathname;
  return {
    error: new StackError(stack),
    request: { method, path, route, traceId },
    kind: "endpoint",
    ip,
  };
}

/** Tells every observer of an error that came outside of the handler of a request. */
export async function tellAll(failure: Failure): Promise<void> {
  await Promise.all(observers.map((observer) => told(observer, failure)));
}

async function followStrays(): Promise<void> {
  while (true) {
    await tellAll(await stray());
  }
}

/** The same as `onRequestError`, with the address of the client. */
export function observe(f: Observer): void {
  observers.push(f);
  if (!isFollowing) {
    isFollowing = true;
    detached(followStrays());
  }
}

/**
 * Calls `f` for each error that no handler catches, after the answer to its request. One of a promise that nobody awaits is
 * among them, and it has an empty request when it came outside of all. What `f` throws goes to the log. The
 * errors that are answers, as an `HttpError` below 500, are not among them.
 * @example
 * ```ts
 * onRequestError((error, request) => {
 *   console.error(`${request.method} ${request.route}: ${error.message}`);
 * });
 * ```
 */
export function onRequestError(
  f: (error: Error, request: FailedRequest, ctx: { kind: HandlerKind; island?: string }) =>
    | void
    | Promise<void>,
): void {
  observe(({ error, request, kind, island }) =>
    f(error, request, island === undefined ? { kind } : { kind, island }));
}

async function told(observer: Observer, failure: Failure): Promise<void> {
  try {
    await observer(failure);
  } catch (error) {
    report(error);
  }
}

/** Tells every observer of `thrown`, which came in the request of `ctx`, and keeps the request until they end. */
export function tell(ctx: Ctx, thrown: unknown): void {
  if (observers.length === 0) {
    return;
  }
  const failure: Failure = {
    error: thrown instanceof Error ? thrown : new Error("No error was thrown"),
    request: {
      method: ctx.method,
      path: ctx.url.pathname,
      route: ctx.pattern$,
      traceId: ctx.traceId,
    },
    kind: ctx.kind$,
    ip: ctx.ip,
  };
  for (const observer of observers) {
    ctx.waitUntil(told(observer, failure));
  }
}
