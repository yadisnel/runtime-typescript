// What the server calls for each request of an application: a program whose `src/main.ts` exports by default an object
// with a `fetch`.
import { elementAt, retyped } from "../lang/native.ts";
import { Ctx } from "./context.ts";
import { drafts } from "./drafts.ts";
import { HttpError, statusOf } from "./http_error.ts";
import { tell } from "./insights.ts";
import { isClientLeft } from "./left.ts";
import {
  requestAnswer,
  requestFail,
  requestHasBody,
  requestHeaders,
  requestPart,
  requestTaken,
} from "./native.ts";
import { InputError } from "./problem.ts";
import type { Request as Asked } from "./request.ts";
import { Response as Answer } from "./response.ts";
import { scrape } from "./scrape.ts";
import { Served } from "./served.ts";
import { servers } from "./servers.ts";
import { traced } from "./traced.ts";

/** The parts of a request, by their number in the runtime. */
const METHOD = 0;
const URL_TEXT = 1;
const ADDRESS = 3;
/** The methods whose requests have no body: one that comes is not for the program. */
const WITHOUT_BODY = ["GET", "HEAD"];
const INTERNAL_ERROR = 500;
/** The status of the line of a request whose client did not wait for its answer. */
const CLIENT_LEFT = 499;
/** The header with the place of a body that the request keeps. No client gets it. */
const KEPT_BODY = ":body";
const PROBLEM_TYPE = "application/problem+json";
/** The methods of the requests of the server for the metrics, the jobs and the settings, which no client can send. */
const SCRAPE = ":metrics";
const JOBS = ":jobs";
const CONFIG = ":config";
const OK = 200;
const NOT_FOUND = 404;
const METRICS_TYPE = "text/plain; version=0.0.4; charset=utf-8";
const JSON_TYPE = "application/json";

/**
 * What answers the requests of a server: the default export of `src/main.ts`, or what a program gives to `serve`.
 * @example
 * ```ts
 * const app: FetchApp = { fetch: (req) => new Response(`${req.method} ${req.url}`) };
 * export default app;
 * ```
 */
export interface FetchApp {
  fetch(req: Request, ctx: Ctx): Promise<Response> | Response;
}

/** An application with what those of the library say of themselves. */
export interface Application extends FetchApp {
  /** Whether it asks for the bodies that pass `limits.body`, as the router does before each handler. */
  readonly takesBodies$?: boolean;
  /** Calls `inner` inside the middleware around all the routes. */
  around?: (ctx: Ctx, inner: () => Promise<Response>) => Promise<Response>;
}

function received(id: number, served: Served): Request {
  const texts = requestHeaders(id);
  const headers: [string, string][] = [];
  for (let place = 0; place + 1 < texts.length; place += 2) {
    headers.push([elementAt(texts, place), elementAt(texts, place + 1)]);
  }
  const method = requestPart(id, METHOD);
  const url = requestPart(id, URL_TEXT);
  const hasBody = requestHasBody(id) && !WITHOUT_BODY.includes(method);
  const request = new Request(url, { method, headers });
  if (hasBody) {
    retyped<Request, Asked>(request).body$ = served.body.open();
  }
  return request;
}

async function answer(id: number, ctx: Ctx, served: Served, response: Response): Promise<void> {
  // What comes now is of the answer: its body, or what goes on after it.
  ctx.kind$ = "endpoint";
  if (response.type === "error") {
    throw new TypeError("The program answered with 'Response.error()'");
  }
  served.status = response.status;
  const headers = texts(ctx.answered(response));
  const say = (text: string, place?: number): void => {
    const all = place === undefined ? headers : [...headers, KEPT_BODY, `${place}`];
    requestAnswer(id, response.status, response.statusText, all, text);
  };
  const own = retyped<Response, Answer>(response);
  const body = own.body$;
  const { place } = body;
  if (place !== undefined) {
    say("", place);
    own.started$();
  } else if (body.isStream) {
    const reader = body.reader();
    const begun = served.begin();
    say("", Number(begun));
    await (ctx.method === "HEAD" ? served.skip(begun, reader) : served.send(begun, reader));
  } else {
    // It stays in the response, with which the program may answer again.
    const { content } = body;
    if (content === null || typeof content === "string") {
      say(content ?? "");
    } else {
      say("", Number(served.leave(content)));
    }
  }
}

/** The names and the values, one after the other. */
function texts(headers: Iterable<[string, string]>): string[] {
  const all: string[] = [];
  for (const [name, value] of headers) {
    all.push(name, value);
  }
  return all;
}

function fail(id: number, ctx: Ctx, served: Served, error: unknown): void {
  if (isClientLeft(error)) {
    served.status = CLIENT_LEFT;
    requestFail(id, CLIENT_LEFT, "", [], "");
    return;
  }
  const status = Number(statusOf(error));
  served.status = status;
  if (status >= INTERNAL_ERROR) {
    served.failure = error instanceof Error ? error : new Error("No error was thrown");
  }
  if (!(error instanceof HttpError)) {
    const stack = error instanceof Error ? error.stack ?? error.message : "No error was thrown";
    requestFail(id, status, "", texts(ctx.refused(new Headers())), stack);
    tell(ctx, error);
    return;
  }
  if (error instanceof InputError) {
    const typed = ctx.refused(error.headers);
    typed.set("content-type", PROBLEM_TYPE);
    requestAnswer(id, status, "", texts(typed), error.document());
    return;
  }
  const logged = status < INTERNAL_ERROR ? "" : error.stack ?? error.message;
  const headers = texts(ctx.refused(error.headers));
  requestFail(id, status, error.expose ? error.message : "", headers, logged);
  if (status >= INTERNAL_ERROR) {
    tell(ctx, error);
  }
}

/** Answers with what the program says of itself, of the content type `type`. */
async function answerOwn(
  id: number,
  type: string,
  told: (() => Promise<string>) | undefined,
): Promise<void> {
  try {
    const text = await told?.();
    if (text === undefined) {
      requestFail(id, NOT_FOUND, "", [], "");
    } else {
      requestAnswer(id, OK, "", ["content-type", type, "cache-control", "no-store"], text);
    }
  } catch (error) {
    const stack = error instanceof Error ? error.stack ?? error.message : "No error was thrown";
    requestFail(id, INTERNAL_ERROR, "", [], stack);
  }
}

/**
 * Answers the request that the server has just given. What `app` throws goes to the log, and the client gets a 500, or a 503
 * when the core has no memory. An `HttpError` is an answer with its status, and one of the client goes to no log.
 */
export async function serve(app: Application): Promise<void> {
  const id = requestTaken();
  const method = requestPart(id, METHOD);
  if (method === SCRAPE) {
    await answerOwn(id, METRICS_TYPE, scrape.collect);
    return;
  }
  if (method === JOBS) {
    await answerOwn(id, JSON_TYPE, scrape.jobs);
    return;
  }
  if (method === CONFIG) {
    await answerOwn(id, JSON_TYPE, scrape.config);
    return;
  }
  const served = new Served(id);
  const ctx = Ctx.received$(received(id, served), requestPart(id, ADDRESS), served);
  served.onFailure = (error): void => tell(ctx, error);
  const end = traced.begin?.(ctx, served);
  const publish = drafts.begin?.(ctx);
  try {
    // Nothing says how long what comes from there lives, so it is apart from what `app` gives, which is in the arena.
    const given = servers.answer?.(id, ctx);
    if (given !== undefined) {
      await answer(id, ctx, served, await given);
    } else {
      if (app.takesBodies$ !== true) {
        await ctx.whole$();
      }
      await answer(id, ctx, served, await app.fetch(ctx.req, ctx));
    }
  } catch (error) {
    fail(id, ctx, served, error);
  }
  publish?.();
  end?.();
}
