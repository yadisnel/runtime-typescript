// The data that a component waits for, in the browser. It is asked for again when what `source` reads changes.
import { effect, signal, Suspended, untrack } from "./signals.ts";

export interface ResourceState {
  loading: () => boolean;
  error: () => Error | undefined;
  refetch: () => Promise<void>;
}

export type Resource<T> = [get: () => T, state: ResourceState];

export function resource<T, S>(source: () => S, fetcher: (source: S) => Promise<T>): Resource<T> {
  const [known, setKnown] = signal<{ value: T } | null>(null);
  const [error, setError] = signal<Error | undefined>(undefined);
  const [isLoading, setLoading] = signal(true);
  let last: Promise<void> = Promise.resolve();
  let asked = 0;
  const ask = async (from: S): Promise<void> => {
    asked += 1;
    const turn = asked;
    try {
      const value = await fetcher(from);
      // The answer of an earlier request is of no use.
      if (turn === asked) {
        setKnown({ value });
        setError(undefined);
      }
    } catch (thrown) {
      if (turn === asked) {
        setError(thrown instanceof Error ? thrown : new Error(`A request threw ${String(thrown)}`));
      }
    }
    if (turn === asked) {
      setLoading(false);
    }
  };
  const refetch = (): Promise<void> => {
    setLoading(true);
    const next = ask(untrack(source));
    last = next;
    return next;
  };
  effect(() => {
    source();
    untrack(refetch);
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
