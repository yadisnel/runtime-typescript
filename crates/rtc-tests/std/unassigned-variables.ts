// @filename: ring.ts
// A cycle of modules: the variables of this one wait for its code to run.
import { shown } from "./main.ts";

let made: (n: number) => Box;

export class Box {
  readonly n: number;

  static {
    made = (n) => new Box(n);
  }

  private constructor(n: number) {
    this.n = n;
  }
}

export function boxOf(n: number): Box {
  return made(n);
}

export function text(n: number): string {
  return shown(boxOf(n).n);
}
// @filename: main.ts
import { boxOf, text } from "./ring.ts";

// Variables without a value where they are declared, read and written by functions (009 FR-008, JD-059).

export function shown(n: number): string {
  return `<${n}>`;
}

let label: string;
export let shared: string;

function readLabel(): string {
  return label;
}

function failure(act: () => string): string {
  try {
    return act();
  } catch (error) {
    return error instanceof ReferenceError ? `${error.code} ${error.message}` : "?";
  }
}

function local(isEarly: boolean): string {
  let value: string;
  const read = (): string => value;
  if (isEarly) {
    return read();
  }
  value = "assigned";
  return read();
}

function fromInside(): string {
  let resolve!: (n: number) => void;
  let got = 0;
  const waits = (give: (set: (n: number) => void) => void): void => give((n) => void (got = n));
  waits((set) => {
    resolve = set;
  });
  resolve(7);
  return `${got}`;
}

function eachTurn(): string {
  const reads: (() => string)[] = [];
  for (let at = 0; at < 2; at += 1) {
    let value: string;
    reads.push(() => value);
    if (at === 0) {
      value = "first";
    }
  }
  return reads.map((read) => failure(read)).join("+");
}

function writtenEarly(): string {
  const write = (): string => {
    count = 5;
    return "written";
  };
  const early = failure(write);
  let count = 1;
  return `${early} ${count} ${write()} ${count}`;
}

export function run(): string {
  const lines = [failure(readLabel)];
  label = "label";
  shared = "shared";
  lines.push(failure(readLabel), failure(() => shared), text(3), `${boxOf(4).n}`);
  lines.push(failure(() => local(true)), local(false), fromInside(), eachTurn(), writtenEarly());
  return lines.join("\n");
}
