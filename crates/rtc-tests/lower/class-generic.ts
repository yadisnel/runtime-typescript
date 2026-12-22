// Generic classes: one struct and one set of functions for each list of type arguments.

class Box<T> {
  constructor(public value: T) {}
  get(): T {
    return this.value;
  }
  set(value: T): void {
    this.value = value;
  }
  map<U>(change: (value: T) => U): Box<U> {
    return new Box(change(this.value));
  }
  static of<V>(value: V): Box<V> {
    return new Box(value);
  }
}

class Pair<A, B> {
  constructor(
    readonly first: A,
    readonly second: B,
  ) {}
  swap(): Pair<B, A> {
    return new Pair(this.second, this.first);
  }
}

class Same<T> extends Pair<T, T> {
  both(): T[] {
    return [this.first, this.second];
  }
}

interface Source<T> {
  next(): T | undefined;
}

class List<T> implements Source<T> {
  #items: T[] = [];
  #at = 0;
  push(...items: T[]): this {
    for (const item of items) {
      this.#items.push(item);
    }
    return this;
  }
  next(): T | undefined {
    const item = this.#items[this.#at];
    this.#at += 1;
    return item;
  }
}

abstract class Reader<T> {
  abstract parse(text: string): T;
  twice(text: string): T[] {
    return [this.parse(text), this.parse(text + text)];
  }
}

class LengthReader extends Reader<number> {
  parse(text: string): number {
    return text === "ab" ? 2 : 4;
  }
}

class TextReader extends Reader<string> {
  parse(text: string): string {
    return `<${text}>`;
  }
}

class Link<T> {
  next: Link<T> | null = null;
  constructor(readonly value: T) {}
  append(value: T): Link<T> {
    const link = new Link(value);
    link.next = this;
    return link;
  }
}

function drain(source: Source<number>): number {
  let total = 0;
  for (let item = source.next(); item !== undefined; item = source.next()) {
    total += item;
  }
  return total;
}

function chain(link: Link<string> | null): string {
  let text = "";
  while (link !== null) {
    text += link.value;
    link = link.next;
  }
  return text;
}

export function run(): string {
  const box = new Box(2);
  box.set(box.get() + 1);
  const text = box.map((n) => `n${n}`).map((s) => ({ s, size: 1 }));
  const list = new List<number>();
  list.push(1, 2, 3).push(4);
  const pair = new Pair("a", 7).swap();
  const same = new Same(true, false);
  let out = `${box.value} ${text.get().s} ${Box.of("of").get()} ${pair.first + 1} ${pair.second}\n`;
  out += `${same.both().length} ${same.second} ${drain(list)} ${chain(new Link("a").append("b").append("c"))}\n`;
  out += `${new LengthReader().twice("ab")[1]} ${new TextReader().twice("ab")[1]}\n`;
  const some: object[] = [box, text, pair, same];
  for (const one of some) {
    out += `${one instanceof Box}${one instanceof Pair}${one instanceof Same} `;
  }
  return out;
}
