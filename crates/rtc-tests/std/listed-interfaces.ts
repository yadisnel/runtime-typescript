interface Finder {
  includes(value: string): boolean;
  indexOf(value: string): number;
}

interface Sized {
  readonly length: number;
}

interface Walked {
  forEach(each: (value: string, index: number) => void): void;
}

interface Stack {
  push(value: string): number;
  pop(): string | undefined;
  readonly length: number;
}

interface Named {
  readonly name: string;
  includes(value: string): boolean;
}

interface Cut {
  slice(from: number): string[];
  map(each: (value: string) => number): number[];
  reverse(): string[];
  at(position: number): string | undefined;
}

interface Users {
  find(id: string): string;
  filter(test: (name: string) => boolean): string[];
}

class Table {
  find(id: string): string {
    return `user ${id}`;
  }

  filter(test: (name: string) => boolean): string[] {
    return ["ann", "bob"].filter(test);
  }
}

class Shelf {
  readonly length = 2;

  includes(value: string): boolean {
    return value === "shelf";
  }

  indexOf(value: string): number {
    return value.length;
  }

  forEach(each: (value: string, index: number) => void): void {
    each("shelf", 9);
  }
}

class Pile {
  readonly #held: string[] = [];

  get length(): number {
    return this.#held.length;
  }

  push(value: string): number {
    return this.#held.push(`pile ${value}`);
  }

  pop(): string | undefined {
    return this.#held.pop();
  }
}

function found(finder: Finder, size: Sized): string {
  return `${finder.includes("b")} ${finder.indexOf("b")} ${size.length}`;
}

function walked(walk: Walked): string {
  const seen: string[] = [];
  walk.forEach((value, index) => {
    seen.push(`${index}${value}`);
  });
  return seen.join();
}

function stacked(stack: Stack): string {
  const before = stack.push("x");
  return `${before} ${stack.length} ${stack.pop()} ${stack.length}`;
}

function cuts(cut: Cut): string {
  const turned = cut.reverse();
  const rest: string[] = cut.slice(1);
  const sizes: number[] = cut.map((value) => value.length);
  turned.push("end");
  return `${turned.join()} ${rest.join()} ${sizes.join()} ${cut.at(-1)} ${cut.at(9)}`;
}

function user(users: Users): string {
  return `${users.find("7")} ${users.filter((name) => name.startsWith("a")).join()}`;
}

export function run(): string {
  const list = ["a", "b"];
  const named: Named = { name: "n", includes: (value) => value === "n" };
  const literal: Finder = { includes: () => true, indexOf: () => 5 };
  const own = ["z"];
  const many = ["aa", "b", "ccc"];
  return [
    found(list, list),
    found(new Shelf(), new Shelf()),
    found(literal, { length: 1 }),
    walked(list),
    walked(new Shelf()),
    stacked(own),
    stacked(new Pile()),
    own.join(),
    `${named.includes("n")} ${named.name}`,
    cuts(many),
    many.join(),
    user(new Table()),
  ].join("|");
}
