// Each function gives a value of one row of the layout contract; `main.rs` reads its bytes.
interface User {
  id: number;
  name: string;
  active: boolean;
}

export function object(): User {
  return { id: 7.5, name: "Ada", active: true };
}

interface Absent {
  a?: boolean;
  text?: string;
  b?: number;
  last: boolean;
}

export function presence(all: boolean): Absent {
  const value: Absent = { last: true };
  if (all) {
    value.a = true;
    value.text = "t";
    value.b = 2.5;
  }
  return value;
}

interface Pointers {
  first: string | null;
  second: string | undefined;
  third: User | null | undefined;
}

export function pointers(): Pointers {
  return { first: null, second: undefined, third: object() };
}

interface Small {
  flag: boolean | null;
  value: number | null | undefined;
  missing: number | null | undefined;
}

export function optionals(): Small {
  return { flag: null, value: -3.5, missing: undefined };
}

interface Mixed {
  first: string | number | boolean;
  second: string | number | boolean;
  third: string | number | boolean;
  fourth: string | number | null;
}

export function unions(): Mixed {
  return { first: true, second: -1.5, third: "u", fourth: null };
}

export function numbers(): number[] {
  const out: number[] = [];
  for (let i = 0; i < 5; i++) {
    out.push(i * 1.5);
  }
  return out;
}

export function booleans(): boolean[] {
  return [true, false, true];
}

export function empty(): string[] {
  return [];
}

export function mixed(): (string | number)[] {
  return ["a", 4];
}

interface Callable {
  bare: (by: number) => number;
  bound: (by: number) => number;
}

export function closures(start: number): Callable {
  let total = start;
  return {
    bare: (by) => by * 2,
    bound: (by) => {
      total += by;
      return total;
    },
  };
}

interface Handler {
  value: number | string | ((by: number) => number);
}

export function wide(): Handler {
  return { value: (by) => by + 1 };
}

interface Big {
  small: bigint;
  large: bigint;
}

export function bigints(): Big {
  return { small: 5n, large: 36893488147419103235n };
}

class Animal {
  age = 3;
  tame = true;

  sound(): number {
    return 1;
  }

  legs(): number {
    return 4;
  }
}

class Bird extends Animal {
  small = true;
  wings = 2;

  override legs(): number {
    return 2;
  }
}

export function animal(): Animal {
  return new Animal();
}

export function bird(): Animal {
  return new Bird();
}

// The vtable has the methods that the program calls.
export function total(first: boolean): number {
  const chosen = first ? animal() : bird();
  return chosen.sound() * 10 + chosen.legs();
}

class Base {
  value = 1.25;
  flag = true;
}

class Derived extends Base {
  other = true;
  more = 6.5;
}

export function derived(): Base {
  return new Derived();
}

export async function waits(gate: Promise<number>, by: number): Promise<number> {
  return (await gate) + by;
}
