// The stand-in of the functions of the runtime for `rt:json` (020 FR-003). The types are gone from the program that runs
// here, so `decoded` takes any value: a program that gives a text of another type is not one for this suite.

interface State {
  /** The place of the next character to read. */
  at: number;
  /** Whether the next entry is the first one of its array or object. */
  isFirst: boolean;
}

const states = new WeakMap<object, State>();

function stateOf(reader: object): State {
  const state = states.get(reader);
  if (state === undefined) {
    throw new Error("the reader is not open");
  }
  return state;
}

/** Moves over the spaces from `state.at`, and gives the character after them. */
function next(text: string, state: State): string {
  while (/[ \t\n\r]/.test(text.charAt(state.at))) {
    state.at += 1;
  }
  return text.charAt(state.at);
}

export function jsonReadOpen(text: string, reader: number[]): void {
  JSON.parse(text);
  states.set(reader, { at: 0, isFirst: false });
}

export function jsonReadNext(text: string, reader: number[]): number {
  const kinds: Record<string, number> = { n: 1, t: 2, f: 2, '"': 4, "[": 5, "{": 6 };
  return kinds[next(text, stateOf(reader))] ?? 3;
}

export function jsonReadEnter(_: string, reader: number[]): void {
  const state = stateOf(reader);
  state.at += 1;
  state.isFirst = true;
}

export function jsonReadMore(text: string, reader: number[]): number {
  const state = stateOf(reader);
  const letter = next(text, state);
  if (letter === "]" || letter === "}") {
    state.at += 1;
    state.isFirst = false;
    return 2;
  }
  if (!state.isFirst) {
    state.at += 1;
  }
  state.isFirst = false;
  return 1;
}

export function jsonReadText(text: string, reader: number[]): string {
  return JSON.parse(jsonReadRaw(text, reader));
}

export function jsonReadKey(text: string, reader: number[]): string {
  const key = jsonReadText(text, reader);
  const state = stateOf(reader);
  next(text, state);
  state.at += 1;
  return key;
}

export function jsonReadRaw(text: string, reader: number[]): string {
  const state = stateOf(reader);
  next(text, state);
  const start = state.at;
  let depth = 0;
  do {
    const [part = ""] = /^(?:"(?:[^"\\]|\\.)*"|[{}[\],:\s]|[^"{}[\],:\s]+)/.exec(text.slice(state.at)) ?? [];
    depth += Number(/^[{[]/.test(part)) - Number(/^[}\]]/.test(part));
    state.at += part.length;
  } while (depth > 0);
  return text.slice(start, state.at);
}

export function jsonReadEnd(): void {
  // `jsonReadOpen` read the whole text.
}

export function jsonReadPaths(_text: string, _reader: number[], places: string[]): string[] {
  return places;
}

export function jsonReadUnique(text: string): string {
  return text;
}

export function decoded<T>(text: string, reader: number[]): T {
  return JSON.parse(jsonReadRaw(text, reader));
}
