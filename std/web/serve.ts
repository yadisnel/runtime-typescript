// What the server calls for each request of an application: a program whose `src/main.ts` exports by default an object
// with a `fetch` (014 FR-001).
import { elementAt } from "../lang/native.ts";
import { Ctx } from "./context.ts";
import { HttpError } from "./http_error.ts";
import {
  requestAnswer,
  requestFail,
  requestHasBody,
  requestHeaders,
  requestPart,
  requestTaken,
} from "./native.ts";

/** The parts of a request, by their number in the runtime. */
const METHOD = 0;
const URL_TEXT = 1;
const BODY = 2;
/** The methods whose requests have no body: one that comes is not for the program. */
const WITHOUT_BODY = ["GET", "HEAD"];
const INTERNAL_ERROR = 500;

/** The default export of `src/main.ts`, with the types that a program writes. */
export interface Application {
  fetch(request: Request, ctx: Ctx): Promise<Response> | Response;
}

function received(id: number): Request {
  const texts = requestHeaders(id);
  const headers: [string, string][] = [];
  for (let place = 0; place + 1 < texts.length; place += 2) {
    headers.push([elementAt(texts, place), elementAt(texts, place + 1)]);
  }
  const method = requestPart(id, METHOD);
  const url = requestPart(id, URL_TEXT);
  const hasBody = requestHasBody(id) && !WITHOUT_BODY.includes(method);
  return new Request(url, { method, headers, body: hasBody ? requestPart(id, BODY) : null });
}

async function answer(id: number, app: Application): Promise<void> {
  const ctx = Ctx.of(received(id), {});
  const response = await app.fetch(ctx.req, ctx);
  if (response.type === "error") {
    throw new TypeError("The program answered with 'Response.error()'");
  }
  requestAnswer(
    id,
    response.status,
    response.statusText,
    texts(ctx.answered(response)),
    await response.text(),
  );
}

/** The names and the values, one after the other. */
function texts(headers: Iterable<[string, string]>): string[] {
  const all: string[] = [];
  for (const [name, value] of headers) {
    all.push(name, value);
  }
  return all;
}

function fail(id: number, error: unknown): void {
  if (!(error instanceof HttpError)) {
    const stack = error instanceof Error ? error.stack ?? error.message : "No error was thrown";
    requestFail(id, INTERNAL_ERROR, "", [], stack);
    return;
  }
  const status = Number(error.status);
  const logged = status < INTERNAL_ERROR ? "" : error.stack ?? error.message;
  requestFail(id, status, error.expose ? error.message : "", texts(error.headers), logged);
}

/**
 * Answers the request that the server has just given. What `app` throws goes to the log, and the client gets a 500. An
 * `HttpError` is an answer with its status (033 FR-011), and one of the client goes to no log.
 */
export async function serve(app: Application): Promise<void> {
  const id = requestTaken();
  try {
    await answer(id, app);
  } catch (error) {
    fail(id, error);
  }
}
