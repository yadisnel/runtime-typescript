// The operations that an `AbortSignal` stops: calls to the crates and waits (031, 034 FR-007, 035).
import type { Call } from "../lang/calls.ts";
import { retyped } from "../lang/native.ts";
import type { AbortSignal as Watched } from "../web/abort.ts";

/** Runs a call until it ends. A signal that is aborted stops it, and its reason is thrown. */
export async function startUnless(call: Call, signal: AbortSignal | undefined): Promise<void> {
  if (signal === undefined) {
    return call.start();
  }
  if (signal.aborted) {
    call.end();
    signal.throwIfAborted();
  }
  const leave = retyped<AbortSignal, Watched>(signal).onAbort$(() => call.cancel());
  try {
    await call.start();
  } finally {
    leave();
  }
  // What went well before the signal stands: the program would not know what to close.
  if (call.hasFailed && signal.aborted) {
    call.end();
    signal.throwIfAborted();
  }
}

/** Waits for some milliseconds, or throws the reason of the signal when it is aborted. */
export async function waitUnless(millis: number, signal: AbortSignal | undefined): Promise<void> {
  signal?.throwIfAborted();
  const over = Promise.withResolvers<void>();
  const timer = setTimeout(() => over.resolve(), millis);
  const leave = signal === undefined
    ? undefined
    : retyped<AbortSignal, Watched>(signal).onAbort$(() => over.resolve());
  await over.promise;
  clearTimeout(timer);
  leave?.();
  signal?.throwIfAborted();
}
