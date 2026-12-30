// A change that is shown before the server has made it (044 FR-015).
import { watchCalls } from "./called.ts";
import { computed, signal } from "./signals.ts";

/** A change that is on the screen until its action ends. */
interface Change<A> {
  readonly value: A;
}

/** What takes out each change that no action has yet. */
let free: (() => void)[] = [];
/** The end of the last call, while it is not there. */
let last: Promise<void> | null = null;
let isWatching = false;

/** Takes out the changes without an action when `ended` does. */
function take(ended: Promise<void>): void {
  const all = free;
  free = [];
  if (all.length > 0) {
    ended.then(() => all.forEach((end) => end()));
  }
}

function watch(): void {
  if (isWatching) {
    return;
  }
  isWatching = true;
  watchCalls((ended) => {
    last = ended;
    take(ended);
    ended.then(() => {
      if (last === ended) {
        last = null;
      }
    });
  });
}

export function useOptimistic<S, A>(state: () => S, apply: (state: S, change: A) => S): [
  optimistic: () => S,
  add: (change: A) => void,
] {
  watch();
  const [changes, setChanges] = signal<readonly Change<A>[]>([]);
  const add = (value: A): void => {
    const change: Change<A> = { value };
    setChanges((all) => [...all, change]);
    free.push(() => setChanges((all) => all.filter((one) => one !== change)));
    // A change that no call follows is of the one that goes on, or of none.
    setTimeout(() => take(last ?? Promise.resolve()));
  };
  const shown = computed(() => changes().reduce((now, { value }) => apply(now, value), state()));
  return [shown, add];
}
