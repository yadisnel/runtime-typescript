// The calls of the actions, for what waits for their end: a change that is shown before it is made, and the
// state of a form. A page without either of them does not have what waits.

/** What a call gives. */
export interface Given<O> {
  readonly value: O;
  /** The end of what the page asks for again after it. */
  readonly fresh: Promise<unknown>;
  /** Whether it takes the person to another page, so that there is no value. */
  readonly isGone: boolean;
}

/**
 * Gets the end of each call when it starts, with its value and its input. The end comes after the queries that the action
 * makes old and never fails; the value of a call without one never comes.
 */
type Watcher = (ended: Promise<void>, value: Promise<unknown>, input: unknown) => void;

const watchers: Watcher[] = [];

export function watchCalls(watcher: Watcher): void {
  watchers.push(watcher);
}

/** What never settles. */
export function never(): Promise<never> {
  return new Promise(() => {});
}

/** Tells of a call. */
export function called(call: Promise<Given<unknown>>, input: unknown): void {
  // The error is for who made the call.
  const ended = call.then(async ({ fresh }) => {
    await fresh;
  }).catch(() => {});
  const value = call.then(({ value, isGone }) => isGone ? never() : value, never);
  watchers.forEach((watcher) => watcher(ended, value, input));
}
