// A key written before a spread that always has it is TS2783; one that the spread may leave is not.

interface Full {
  at: number;
  name: string;
}

interface Partly {
  at?: number;
  name: string;
}

class Clock {
  at = 1;
  readonly #hidden = 2;

  tick(): number {
    return this.#hidden;
  }

  get hour(): number {
    return 3;
  }
}

declare const full: Full;
declare const partly: Partly;
declare const either: Full | Partly;
declare const both: Full | { at: string };
declare const maybe: Full | undefined;
declare const many: Full | { at: string } | undefined;
declare const flag: boolean;
declare const clock: Clock;
declare const mixed: Full & { extra: boolean };
declare const exact: { at: number | undefined };

const at = 5;

export const written = { at: 1, ...full };
export const short = { at, ...full };
export const method = { at(): number { return 1; }, ...full };
export const getter = { get at(): number { return 1; }, ...full };
export const setter = { set at(value: number) { void value; }, ...full };
export const quoted = { "at": 1, ...full };
export const computed = { ["at"]: 1, ...full };
export const optional = { at: 1, ...partly };
export const two = { at: 1, name: "a", ...full };
export const twice = { at: 1, ...full, ...exact };
export const between = { at: 1, ...partly, ...full };
export const after = { ...full, at: 1, ...full };
export const spreadFirst = { ...full, ...full };
export const ofUnion = { at: 1, name: "a", ...either };
export const ofBoth = { at: 1, name: "a", ...both };
export const ofMaybe = { at: 1, ...maybe };
export const ofMany = { at: 1, ...many };
export const guarded = { at: 1, ...(flag && full) };
export const chosen = { at: 1, ...(flag ? { at: 2 } : {}) };
export const chosenTwo = { at: 1, ...(flag ? { at: 2 } : { at: 3 }) };
export const chosenOther = { at: 1, ...(flag ? { at: 2 } : { name: 3 }) };
export const defaulted = { at: 1, ...(maybe ?? {}) };
export const ofClass = { at: 1, tick: 2, hour: 3, ...clock };
export const crossed = { at: 1, extra: 2, ...mixed };
export const undefinedValue = { at: 1, ...exact };
export const contextual: Full = { at: 1, name: "a", ...full };
export const nested = { inner: { at: 1, ...full }, at: 2, ...partly };
export const literal = { at: 1, ...{ at: 2 } };
export const list = { length: 1, ...[1, 2] };

function take(given: Full): number {
  return given.at;
}

export const passed = take({ at: 1, ...full });

type Shape = { kind: "a"; at: number; name: string } | { kind: "b" };

export const member: Shape = { kind: "a", name: "b", ...full };
export const listed: Full[] = [{ name: "a", ...full }];
export const kept: Partly = { at: 1, ...partly };

export function given(): Full {
  return { at: 1, ...full };
}
