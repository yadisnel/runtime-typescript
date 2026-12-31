// The component that is called now, for what it asks for: `resource` finds it here without the code of the elements.

/** What a component asked for, which it finds again when it is called again. */
export interface Requests {
  /** What the call before asked for in this place, after `again` knows of it, or what `ask` gives the first time. */
  take<T>(ask: () => T, again: (known: T) => void): T;
}

let current: Requests | null = null;

/** What the component that is called now asked for. */
export function requests(): Requests | null {
  return current;
}

/** Makes `requests` those of the component that is called now; gives the ones before. */
export function exchange(requests: Requests | null): Requests | null {
  const before = current;
  current = requests;
  return before;
}
