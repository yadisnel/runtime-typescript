// What the server does before the program, in the tests: `crates/rt-std-http` answers the requests for the files and
// follows the rules of `rt.toml`.

import { retyped } from "../lang/native.ts";
import { bytesFrom } from "../web/call_bytes.ts";
import { numberOf } from "../web/native.ts";
import type { Request as Asked } from "../web/request.ts";
import { Response as Answer } from "../web/response.ts";
import type { Served } from "../web/served.ts";

/** The operation of `crates/rt-std-http/src/ahead_calls.rs`. */
const AHEAD: i64 = 37;
/** The place of the length of the body in its answer, after the status. */
const LENGTH: i64 = 1;

/** `request` for another URL. */
function moved(request: Request, url: string): Request {
  const { method, headers, signal } = request;
  const other = new Request(url, { method, headers, signal });
  retyped<Request, Asked>(other).body$ = retyped<Request, Asked>(request).body$;
  return other;
}

/** The answer that the server gives without the application, or the request that the application gets. */
export function aheadOf(request: Request, served: Served): Response | Request {
  const { origin, pathname, search } = new URL(request.url);
  const target = pathname + search;
  const call = served.call(AHEAD).text(request.method).text(target);
  for (const [name, value] of request.headers) {
    call.text(name).text(value);
  }
  call.now();
  const status = numberOf(call.numberAt(0));
  if (status === 0) {
    const own = call.textAt(0);
    call.end();
    return own === "" || own === target ? request : moved(request, origin + own);
  }
  const fields = call.texts();
  const bytes = bytesFrom(call, call.numberAt(LENGTH));
  call.end();
  const headers: [string, string][] = [];
  for (let at = 0; at + 1 < fields.length; at += 2) {
    headers.push([fields[at] ?? "", fields[at + 1] ?? ""]);
  }
  const hasBody = bytes.length > 0 && request.method !== "HEAD";
  return retyped<Answer, Response>(new Answer(hasBody ? bytes : null, { status, headers }));
}
