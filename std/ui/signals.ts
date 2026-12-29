// The values that change (042 FR-001). A page is rendered once on the server, so there nothing runs again.

type Getter<T> = () => T;
type Setter<T> = (value: T | ((previous: T) => T)) => void;

export interface SignalOptions<T> {
  equals?: (a: T, b: T) => boolean;
}

export function signal<T>(initial: T, options: SignalOptions<T> = {}): [
  get: Getter<T>,
  set: Setter<T>,
] {
  const equals = options.equals ?? ((a: T, b: T): boolean => Object.is(a, b));
  let value = initial;
  const set = (given: T | ((previous: T) => T)): void => {
    const next = typeof given === "function" ? (given as (previous: T) => T)(value) : given;
    if (!equals(value, next)) {
      value = next;
    }
  };
  return [() => value, set];
}

export type SetStoreFunction<T extends object> = (change: (state: T) => void) => void;

export function store<T extends object>(initial: T): [state: T, set: SetStoreFunction<T>] {
  return [initial, (change) => change(initial)];
}

export function computed<T>(f: () => T): () => T {
  return f;
}

export function batch<T>(f: () => T): T {
  return f();
}

export function untrack<T>(f: () => T): T {
  return f();
}

/** Never runs on the server. */
export function effect(_f: () => void | (() => void)): void {}

/** Never runs on the server. */
export function onMount(_f: () => void | (() => void)): void {}

/** Never runs on the server. */
export function onCleanup(_f: () => void): void {}
