// An array, a tuple or a string where an interface is asked for: its members have the types the library declares.
interface Users {
  find(id: string): string;
}

interface Filtered {
  filter(test: (name: string) => boolean): string[];
}

interface Finder {
  includes(value: string): boolean;
  indexOf(value: string): number;
}

interface Counted {
  includes(value: number): boolean;
}

interface Cut {
  slice(from: number): Cut;
  readonly length: number;
}

interface Stack {
  push(value: string): number;
  pop(): string | undefined;
}

interface Popped {
  pop(): string;
}

interface Mapped {
  map(each: (value: string) => number): number[];
}

interface Texts {
  map(each: (value: string) => number): string[];
}

interface Split {
  split(by: string): string[];
}

interface Halves {
  split(by: string): number[];
}

interface Sized {
  readonly length: string;
}

declare const words: string[];
declare const fixed: readonly string[];
declare const pair: [string, number];

export const users: Users = words;
export const filtered: Filtered = words;
export const finder: Finder = words;
export const finderOfText: Finder = "text";
export const finderOfPair: Finder = pair;
export const counted: Counted = words;
export const countedOfPair: Counted = pair;
export const cut: Cut = words;
export const cutOfText: Cut = "text";
export const stack: Stack = words;
export const stackOfFixed: Stack = fixed;
export const popped: Popped = words;
export const mapped: Mapped = words;
export const texts: Texts = words;
export const split: Split = "a b";
export const halves: Halves = "a b";
export const sized: Sized = words;
export const inside: { users: Users } = { users: words };
