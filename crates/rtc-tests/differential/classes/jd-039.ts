// divergence: JD-039
// A method takes a list of its type.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

class Box<T> {
  #items: T[] = [];
  take(items: T[]): number {
    this.#items = items;
    return this.#items.length;
  }
}

export function run(): string {
  const loose = new Box<number | undefined>();
  loose.take([undefined]);
  const box: Box<number | undefined> = new Box<number>();
  return told(() => box.take([undefined]));
}

console.log(run());
