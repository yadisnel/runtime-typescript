// What the server does before the program, in the tests: `crates/rt-std-http` answers the requests for the files and
// follows the rules of `rt.toml`.

import type { Call } from "../lang/calls.ts";
import { retyped } from "../lang/native.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { streamOf } from "../web/arriving.ts";
import { bytesFrom, done, withBytes } from "../web/call_bytes.ts";
import { numberOf } from "../web/native.ts";
import type { Request as Asked } from "../web/request.ts";
import { Response as Answer } from "../web/response.ts";
import type { Served } from "../web/served.ts";

/** The operations of `crates/rt-std-http/src/ahead_calls.rs`. */
const AHEAD: i64 = 37;
const ELSEWHERE: i64 = 38;
const MORE: i64 = 39;
const LEAVE: i64 = 40;
/** The status of a request that a rewrite sends to another server. */
const IS_ELSEWHERE = 1;
/** The statuses whose answers have no body. */
const WITHOUT_BODY: readonly number[] = [204, 205, 304];
/** The place of the length of the body in its answer, after the status. */
const LENGTH: i64 = 1;

/** `request` for another URL. */
function moved(request: Request, url: string): Request {
  const { method, headers, signal } = request;
  const other = new Request(url, { method, headers, signal });
  retyped<Request, Asked>(other).body$ = retyped<Request, Asked>(request).body$;
  return other;
}

/** A call with what the server knows of `request` before its body. */
function asked(operation: i64, request: Request, served: Served): Call {
  const { pathname, search } = new URL(request.url);
  const call = served.call(operation).text(request.method).text(pathname + search);
  for (const [name, value] of request.headers) {
    call.text(name).text(value);
  }
  return call;
}

/** The headers of an answer, whose names and values are the texts of `call`. */
function headersOf(call: Call): [string, string][] {
  const fields = call.texts();
  const headers: [string, string][] = [];
  for (let at = 0; at + 1 < fields.length; at += 2) {
    headers.push([fields[at] ?? "", fields[at + 1] ?? ""]);
  }
  return headers;
}

/** The next bytes of the body `place` of another server. */
async function more(place: i64, served: Served): Promise<Uint8Array> {
  const call = served.call(MORE).number(place);
  await call.start();
  if (call.hasFailed) {
    call.end();
    throw new TypeError("The answer of the server of a rewrite is not whole");
  }
  const part = bytesFrom(call, call.numberAt(0));
  call.end();
  return part;
}

/** The answer of the server where a rewrite sends `request`. */
export async function elsewhere(request: Request, served: Served): Promise<Response> {
  const body = await retyped<Request, Asked>(request).bytes();
  const call = withBytes(asked(ELSEWHERE, request, served), body);
  await call.start();
  const place = call.numberAt(0);
  const status = numberOf(call.numberAt(1));
  const headers = headersOf(call);
  const bytes = bytesFrom(call, call.numberAt(2));
  call.end();
  const parts = { status, headers };
  if (place === 0) {
    // The other server did not answer.
    return retyped<Answer, Response>(new Answer(bytes, parts));
  }
  const leave = (): void => {
    done(served.call(LEAVE).number(place));
  };
  if (request.method === "HEAD" || WITHOUT_BODY.includes(status)) {
    leave();
    return retyped<Answer, Response>(new Answer(null, parts));
  }
  const stream = streamOf({ part: () => more(place, served), leave }, undefined);
  return retyped<Answer, Response>(new Answer(stream, parts));
}

/**
 * The answer that the server gives without the application, or the request that the application gets; nothing when
 * `elsewhere` gives the answer.
 */
export function aheadOf(request: Request, served: Served): Response | Request | undefined {
  const { origin, pathname, search } = new URL(request.url);
  const target = pathname + search;
  const call = asked(AHEAD, request, served);
  call.now();
  const status = numberOf(call.numberAt(0));
  if (status === 0) {
    const own = call.textAt(0);
    call.end();
    return own === "" || own === target ? request : moved(request, origin + own);
  }
  if (status === IS_ELSEWHERE) {
    call.end();
    return undefined;
  }
  const headers = headersOf(call);
  const bytes = bytesFrom(call, call.numberAt(LENGTH));
  call.end();
  const hasBody = bytes.length > 0 && request.method !== "HEAD";
  return retyped<Answer, Response>(new Answer(hasBody ? bytes : null, { status, headers }));
}
