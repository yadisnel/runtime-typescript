import { onAborted } from "./aborted.ts";
import type { Line } from "./line.ts";

/**
 * Waits in `line`, as what `asked` makes of the function that ends the wait. When `signal` aborts first it leaves the
 * line, rejects with the reason and runs `left`.
 */
export async function turn<T>(
  line: Line<T>,
  asked: (wake: () => void) => T,
  signal: AbortSignal | undefined,
  left: () => void,
): Promise<void> {
  const { promise, resolve, reject } = Promise.withResolvers<void>();
  const place = line.add(asked(() => resolve()));
  const forget = onAborted(signal, () => {
    if (line.leave(place)) {
      reject(signal?.reason);
      left();
    }
  });
  try {
    await promise;
  } finally {
    forget();
  }
}
