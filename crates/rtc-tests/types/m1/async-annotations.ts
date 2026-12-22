// The declared type of an `async` function is the library's `Promise`.

interface Thenable<T> {
  then(done: (value: T) => void): void;
}

export async function right(): Promise<number> {
  return 1;
}
export async function plain(): number {
  return 1;
}
export const arrow = async (): string => "a";
export const own = async (): Thenable<number> => 1;
export class Jobs {
  async run(): void {}
  async wait(): Promise<void> {}
}
export async function* steps(): AsyncGenerator<number> {
  yield 1;
}

// An alias of a generic of the library is that generic.
type Later<T> = Promise<T>;
type Many<T> = Later<T[]>;
type Steps<T> = Iterable<T>;
export async function later(): Later<number> {
  return "a";
}
export async function many(): Many<number> {
  return ["a"];
}
export function each(steps: Steps<number>) {
  for (const step of steps) {
    const text: string = step;
    console.log(text);
  }
}

// A literal an `async` function returns is checked member by member.
export async function extra(): Promise<{ a: number }> {
  return { a: 1, c: 2 };
}
export const pair = async (): Promise<[number, string]> => [1, 2];
export const wrong = async (): Promise<{ a: number }> => ({ a: "x" });
