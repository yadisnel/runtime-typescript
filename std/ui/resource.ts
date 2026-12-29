// The data that a component waits for (042 R5).
import { calling, Suspended } from "./component.ts";

export interface ResourceState {
  loading: () => boolean;
  error: () => Error | undefined;
  refetch: () => Promise<void>;
}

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

export function resource<T, S>(source: () => S, fetcher: (source: S) => Promise<T>): Resource<T> {
  const call = calling();
  const place = call.next;
  call.next += 1;
  const known = call.requests[place];
  const asked = known instanceof Asked ? known as Asked<T> : new Asked(() => fetcher(source()));
  if (known === undefined) {
    call.requests.push(asked);
  }
  const get = (): T => {
    if (asked.isLoading) {
      throw new Suspended(asked.ended);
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
