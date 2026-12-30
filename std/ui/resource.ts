// The data that a component waits for (042 R5).
import { retyped } from "../lang/native.ts";
import { requests, Suspended } from "./component.ts";

/** How the reading of a resource goes. */
export interface ResourceState {
  loading: () => boolean;
  error: () => Error | undefined;
  refetch: () => Promise<void>;
}

/** The function that gives the value of a resource, and its state. */
export type Resource<T> = [get: () => T, state: ResourceState];

/** What a call of `resource` asked for. */
class Asked<T> {
  value: T | undefined = undefined;
  error: Error | undefined = undefined;
  isLoading = true;
  readonly ended: Promise<void>;

  constructor(fetched: () => Promise<T>) {
    this.ended = this.#take(fetched);
  }

  async #take(fetched: () => Promise<T>): Promise<void> {
    try {
      this.value = await fetched();
    } catch (error) {
      this.error = error instanceof Error ? error : new Error(`A request threw ${String(error)}`);
    }
    this.isLoading = false;
  }
}

/**
 * A value that is fetched, and fetched again when what it depends on changes.
 * @example
 * ```ts
 * function User(props: { id: number }) {
 *   const [user] = resource(() => props.id, async (id) => ({ id, name: "Ada" }));
 *   return <p>{user().name}</p>;
 * }
 * ```
 */
export function resource<T, S>(source: () => S, fetcher: (source: S) => Promise<T>): Resource<T> {
  const all = requests();
  const known = all.take(() => new Asked(() => fetcher(source())));
  const asked = known instanceof Asked
    ? retyped<typeof known, Asked<T>>(known)
    : new Asked(() => fetcher(source()));
  const get = (): T => {
    if (asked.isLoading) {
      throw new Suspended(asked.ended, all);
    }
    if (asked.error !== undefined) {
      throw asked.error;
    }
    return asked.value as T;
  };
  const state: ResourceState = {
    loading: () => asked.isLoading,
    error: () => asked.error,
    refetch: () => asked.ended,
  };
  return [get, state];
}
