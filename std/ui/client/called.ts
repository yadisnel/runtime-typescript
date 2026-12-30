// The calls of the actions, for what waits for their end (044 FR-015): a change that is shown before it is made, and the
// state of a form. A page without either of them does not have what waits.

/** Gets the end of each call when it starts. The end comes after the queries that the action makes old, and never fails. */
type Watcher = (ended: Promise<void>) => void;

const watchers: Watcher[] = [];

export function watchCalls(watcher: Watcher): void {
  watchers.push(watcher);
}

/** Tells of a call. `fresh` gives what the page asks for again after it. */
export function called(call: Promise<{ readonly fresh: Promise<unknown> }>): void {
  // The error is for who made the call.
  const ended = call.then(async ({ fresh }) => {
      await fresh;
    }).catch(() => {});
  watchers.forEach((watcher) => watcher(ended));
}
