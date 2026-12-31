// The files of the program in its tests: `crates/rt-std-http` answers the requests for them with the rules of the server.

import { retyped } from "../lang/native.ts";
import { bytesFrom } from "../web/call_bytes.ts";
import { numberOf } from "../web/native.ts";
import { Response as Answer } from "../web/response.ts";
import type { Served } from "../web/served.ts";

/** The operation of `crates/rt-std-http/src/ahead_calls.rs`. */
const AHEAD: i64 = 37;
/** The place of the length of the body in its answer, after the status. */
const LENGTH: i64 = 1;

/** The answer to a request for a file of the program, or nothing when the request is for the application. */
export function aheadOf(request: Request, served: Served): Response | undefined {
  const { pathname, search } = new URL(request.url);
  const call = served.call(AHEAD).text(request.method).text(pathname + search);
  for (const [name, value] of request.headers) {
    call.text(name).text(value);
  }
  call.now();
  const status = numberOf(call.numberAt(0));
  if (status === 0) {
    call.end();
    return undefined;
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
