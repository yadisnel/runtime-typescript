// What answers the requests of a test in place of the servers (055 FR-004).
import { Bytes } from "../../bytes/bytes.ts";
import { retyped } from "../../lang/native.ts";
import { NetError } from "../../net/errors.ts";
import { wholeOf, wrapped } from "../../net/native.ts";
import type { AbortSignal as Watched } from "../../web/abort.ts";
import type { Opened, Outgoing } from "./exchange.ts";

/** Gives the answer to a request that goes to no server. */
type Answerer = (request: Outgoing) => Promise<Response>;

const NANOS_PER_MILLI = 1e6;

let answerer: Answerer | null = null;
/** The bodies that nobody has read, under numbers below 0, which no body of a server has. */
const bodies = new Map<i64, Bytes>();
let lastBody: i64 = 0;

/** Sends the requests of this core to `given` from now on, or to their servers again. */
export function replaceServers(given: Answerer | null): void {
  answerer = given;
}

export function replacement(): Answerer | null {
  return answerer;
}

/** A body that came from no server. */
export function takeReplaced(id: i64): Bytes {
  const body = bodies.get(id) ?? Bytes.empty();
  bodies.delete(id);
  return body;
}

function failure(code: string): NetError {
  return new NetError(`request ${code}`, code, "request");
}

/** What `run` gives, unless its time or its signal ends before. */
async function unlessOver(
  run: Promise<Response>,
  { limit }: Outgoing,
  signal: AbortSignal | undefined,
): Promise<Response> {
  const over = Promise.withResolvers<Response>();
  const timer = limit < 0
    ? undefined
    : setTimeout(
        () => over.reject(failure("ETIMEDOUT")),
        Math.ceil(Number(limit) / NANOS_PER_MILLI),
      );
  const leave = signal === undefined
    ? undefined
    : retyped<AbortSignal, Watched>(signal).onAbort$(() => over.reject(signal.reason));
  try {
    return await Promise.race([run, over.promise]);
  } finally {
    clearTimeout(timer);
    leave?.();
  }
}

/** The start of the answer that `run` gives to a request. */
export async function openReplaced(
  run: Answerer,
  request: Outgoing,
  signal: AbortSignal | undefined,
): Promise<Opened> {
  signal?.throwIfAborted();
  const answer = await unlessOver(run(request), request, signal);
  if (answer.type === "error") {
    throw failure("ECONNRESET");
  }
  lastBody -= 1;
  const body = lastBody;
  bodies.set(body, Bytes.view(await answer.bytes()));
  const { statusText: reason, headers } = answer;
  return { status: wrapped<i64, i32>(wholeOf(answer.status)), reason, headers, body };
}
