// The values that change. A page is rendered once on the server, so there nothing runs again.

type Getter<T> = () => T;
type Setter<T> = (value: T | ((previous: T) => T)) => void;

/** When a new value of a signal counts as a change. */
export interface SignalOptions<T> {
  equals?: (a: T, b: T) => boolean;
}

/**
 * A value that tells what depends on it when it changes: a function to read it and another to set it.
 * @example
 * ```ts
 * const [count, setCount] = signal(1);
 * setCount((previous) => previous + 1);
 * console.log(count()); // 2
 * ```
 */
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

/** What changes the state of a store. */
export type SetStoreFunction<T extends object> = (change: (state: T) => void) => void;

/**
 * An object whose properties tell what depends on them when they change.
 * @example
 * ```ts
 * const [cart, change] = store({ items: ["pear"] });
 * change((all) => {
 *   all.items.push("plum");
 * });
 * console.log(cart.items.length); // 2
 * ```
 */
export function store<T extends object>(initial: T): [state: T, set: SetStoreFunction<T>] {
  return [initial, (change) => change(initial)];
}

/**
 * A value that is worked out from signals, and again when they change.
 * @example
 * ```ts
 * const [price, setPrice] = signal(10);
 * const total = computed(() => price() * 2);
 * setPrice(20);
 * console.log(total()); // 40
 * ```
 */
export function computed<T>(f: () => T): () => T {
  return f;
}

/**
 * Runs `f` and tells what depends on its changes once, at its end.
 * @example
 * ```ts
 * const [first, setFirst] = signal("Ada");
 * const [last, setLast] = signal("Byron");
 * batch(() => {
 *   setFirst("Grace");
 *   setLast("Hopper");
 * });
 * console.log(`${first()} ${last()}`); // Grace Hopper
 * ```
 */
export function batch<T>(f: () => T): T {
  return f();
}

/**
 * Reads signals without depending on them.
 * @example
 * ```ts
 * const [count] = signal(3);
 * console.log(untrack(count)); // 3
 * ```
 */
export function untrack<T>(f: () => T): T {
  return f();
}

/**
 * Never runs on the server.
 * @example
 * ```ts
 * import { island } from "rt:ui";
 * function Clock() {
 *   const [turns, setTurns] = signal(0);
 *   effect(() => {
 *     const timer = setInterval(() => setTurns((count) => count + 1), 1_000);
 *     return () => clearInterval(timer);
 *   });
 *   return <p>{turns()}</p>;
 * }
 * export const LiveClock = island(Clock);
 * ```
 */
export function effect(_f: () => void | (() => void)): void {}

/**
 * Never runs on the server.
 * @example
 * ```ts
 * import { island } from "rt:ui";
 * function Search() {
 *   onMount(() => console.log("the search is in the page"));
 *   return <input type="search" />;
 * }
 * export const LiveSearch = island(Search);
 * ```
 */
export function onMount(_f: () => void | (() => void)): void {}

/**
 * Never runs on the server.
 * @example
 * ```ts
 * function Player() {
 *   onCleanup(() => console.log("the player is gone"));
 *   return <p>Playing</p>;
 * }
 * ```
 */
export function onCleanup(_f: () => void): void {}
