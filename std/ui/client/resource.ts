// The data that a component waits for, in the browser. It is asked for again when what `source` reads changes.
import { effect, signal, Suspended, untrack } from "./signals.ts";

export interface ResourceState {
  loading: () => boolean;
  error: () => Error | undefined;
  refetch: () => Promise<void>;
}

export type Resource<T> = [get: () => T, state: ResourceState];

/**
 * One request is on its way, and at most another one waits for its end: however many times it is asked for again, the value
 * comes from a request that started after.
 */
export function resource<T, S>(source: () => S, fetcher: (source: S) => Promise<T>): Resource<T> {
  const [known, setKnown] = signal<{ value: T } | null>(null);
  const [error, setError] = signal<Error | undefined>(undefined);
  const [isLoading, setLoading] = signal(true);
  let last: Promise<void> = Promise.resolve();
  let isAsking = false;
  /** The request that waits for the end of the last one. */
  let next: Promise<void> | null = null;
  /** Counts the values of `source`: a request for an earlier one is of no use. */
  let turn = 0;
  const ask = async (): Promise<void> => {
    const own = turn;
    let given: { value: T } | Error;
    try {
      given = { value: await fetcher(untrack(source)) };
    } catch (thrown) {
      given = thrown instanceof Error ? thrown : new Error(`A request threw ${String(thrown)}`);
    }
    if (own !== turn) {
      await last;
      return;
    }
    isAsking = false;
    if (given instanceof Error) {
      setError(given);
    } else {
      setKnown(given);
      setError(undefined);
    }
    setLoading(next !== null);
  };
  const start = (): Promise<void> => {
    isAsking = true;
    setLoading(true);
    last = ask();
    return last;
  };
  const refetch = (): Promise<void> => {
    if (!isAsking) {
      return start();
    }
    const own = turn;
    next ??= last.then(() => {
      if (own !== turn) {
        return last;
      }
      next = null;
      return start();
    });
    return next;
  };
  effect(() => {
    source();
    turn += 1;
    next = null;
    untrack(start);
  });
  const get = (): T => {
    const thrown = error();
    if (thrown !== undefined) {
      throw thrown;
    }
    const now = known();
    if (now === null) {
      throw new Suspended(last);
    }
    return now.value;
  };
  return [get, { loading: isLoading, error, refetch }];
}
