/** Runs `then` when `signal`, which is not aborted yet, aborts. What it gives takes that away. */
export function onAborted(signal: AbortSignal | undefined, then: () => void): () => void {
  signal?.addEventListener("abort", then, { once: true });
  return () => signal?.removeEventListener("abort", then);
}
