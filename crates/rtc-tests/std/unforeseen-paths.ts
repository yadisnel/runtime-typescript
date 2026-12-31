// The object that a wider type let into a place, read where the code already knew the one that was there before, and by
// what reads the properties without naming them: the copies, the lists of names, the formats, the comparisons and the walks.
// @requests: 3
import { msgpack } from "rt:encoding";

type A = { x: number };
type B = { y: string; z: number };
type Word = { x: string };
type Deep = { x: { deep: string } };

let kept: unknown;

function text(from: string): string {
  return `${from} of the request`;
}

function other(): B {
  return { y: text("y"), z: 1 };
}

function told(name: string, error: unknown): string {
  return `${name} ${error instanceof TypeError ? "TypeError" : "another error"}`;
}

function attempt(name: string, action: () => unknown): string {
  try {
    return `${name} ${String(action())}`;
  } catch (error) {
    return told(name, error);
  }
}

async function later(name: string, action: () => Promise<unknown>): Promise<string> {
  try {
    return `${name} ${String(await action())}`;
  } catch (error) {
    return told(name, error);
  }
}

function between(): number {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | B } = narrow;
  const first = narrow.d.x;
  wide.d = other();
  return first + narrow.d.x;
}

function heldBefore(): number {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | B } = narrow;
  const one = narrow.d;
  const first = one.x;
  wide.d = other();
  return first + one.x;
}

function takenAgain(): number {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | B } = narrow;
  let one = narrow.d;
  const first = one.x;
  wide.d = other();
  one = narrow.d;
  return first + one.x;
}

function inLoop(): number {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | B } = narrow;
  let sum = 0;
  for (let turn = 0; turn < 4; turn++) {
    sum += narrow.d.x;
    if (turn === 1) wide.d = other();
  }
  return sum;
}

function wordInLoop(): string {
  const narrow: { d: Word } = { d: { x: "a" } };
  const wide: { d: Word | Deep } = narrow;
  let all = "";
  for (let turn = 0; turn < 4; turn++) {
    all += narrow.d.x;
    if (turn === 1) wide.d = { x: { deep: text("deep") } };
  }
  return all;
}

async function acrossAwait(): Promise<number> {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | B } = narrow;
  const change = async () => {
    await Promise.resolve();
    wide.d = other();
  };
  const first = narrow.d.x;
  await change();
  return first + narrow.d.x;
}

async function awaitInLoop(): Promise<number> {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | B } = narrow;
  let sum = 0;
  for (let turn = 0; turn < 4; turn++) {
    sum += narrow.d.x;
    await Promise.resolve();
    if (turn === 1) wide.d = other();
  }
  return sum;
}

async function heldAcrossAwait(): Promise<number> {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | B } = narrow;
  const one = narrow.d;
  const first = one.x;
  wide.d = other();
  await Promise.resolve();
  return first + one.x;
}

function holding(): { d: A } {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | B } = narrow;
  wide.d = other();
  return narrow;
}

function wordHolding(): { d: Word } {
  const narrow: { d: Word } = { d: { x: "a" } };
  const wide: { d: Word | Deep } = narrow;
  wide.d = { x: { deep: text("deep") } };
  return narrow;
}

function list(): A[] {
  const narrow: A[] = [{ x: 2 }, { x: 1 }];
  const wide: (A | B)[] = narrow;
  wide.push(other());
  return narrow;
}

function words(): Word[] {
  const narrow: Word[] = [{ x: "b" }, { x: "a" }];
  const wide: (Word | Deep)[] = narrow;
  wide.push({ x: { deep: text("deep") } });
  return narrow;
}

function copies(): string[] {
  return [
    attempt("json", () => JSON.stringify(holding())),
    attempt("json-word", () => JSON.stringify(wordHolding())),
    attempt("json-list", () => JSON.stringify(list())),
    attempt("packed", () => msgpack.encode(holding()).length),
    attempt("packed-word", () => msgpack.encode(wordHolding()).length),
    attempt("spread", () => ({ ...holding().d }).x),
    attempt("spread-word", () => {
      kept = { ...wordHolding().d };
      return "kept";
    }),
    attempt("clone", () => structuredClone(holding()).d.x),
    attempt("clone-word", () => structuredClone(wordHolding()).d.x),
    attempt("pattern", () => {
      const { d: { x } } = holding();
      return x;
    }),
    attempt("pattern-rest", () => {
      const { ...rest } = holding().d;
      return rest.x;
    }),
    attempt("pattern-word", () => {
      const { d: { x = "none" } } = wordHolding();
      return x;
    }),
    attempt("keys", () => Object.keys(holding().d)),
    attempt("values", () => Object.values(wordHolding().d).map((one) => one.length)),
    attempt("entries", () => Object.entries(wordHolding().d).map(([name, one]) => name + one)),
  ];
}

function walks(): string[] {
  const map = new Map<string, Word>([["a", { x: "a" }]]);
  const wideMap: Map<string, Word | Deep> = map;
  wideMap.set("b", { x: { deep: text("deep") } });
  const set = new Set<Word>([{ x: "a" }]);
  const wideSet: Set<Word | Deep> = set;
  wideSet.add({ x: { deep: text("deep") } });
  return [
    attempt("sort", () => list().sort((a, b) => a.x - b.x).length),
    attempt("sort-word", () => words().sort((a, b) => a.x.localeCompare(b.x)).length),
    attempt("to-sorted", () => words().toSorted((a, b) => a.x < b.x ? -1 : 1).length),
    attempt("for-of", () => {
      let all = "";
      for (const { x } of words()) all += x;
      return all;
    }),
    attempt("for-each", () => {
      let all = "";
      words().forEach((one) => all += one.x);
      return all;
    }),
    attempt("reduce", () => list().reduce((sum, one) => sum + one.x, 0)),
    attempt("find", () => words().find((one) => one.x === "none")?.x),
    attempt("spread-list", () => [...words()].map((one) => one.x.length)),
    attempt("from", () => Array.from(words(), (one) => one.x.length)),
    attempt("map-for-each", () => {
      let all = "";
      map.forEach((one) => all += one.x);
      return all;
    }),
    attempt("map-entries", () => {
      let all = "";
      for (const [name, one] of map) all += name + one.x;
      return all;
    }),
    attempt("map-values", () => [...map.values()].map((one) => one.x.length)),
    attempt("set-for-each", () => {
      let all = "";
      set.forEach((one) => all += one.x);
      return all;
    }),
    attempt("set-for-of", () => {
      let all = "";
      for (const one of set) all += one.x;
      return all;
    }),
  ];
}

export async function run(): Promise<string> {
  const known = [
    attempt("between", between),
    attempt("held-before", heldBefore),
    attempt("taken-again", takenAgain),
    attempt("in-loop", inLoop),
    attempt("word-in-loop", wordInLoop),
    await later("across-await", acrossAwait),
    await later("await-in-loop", awaitInLoop),
    await later("held-across-await", heldAcrossAwait),
  ];
  return [...known, ...copies(), ...walks(), `${kept === undefined}`].join("\n");
}
