// Values of type `this`: fields, parameters, results and what they give through a class that extends theirs.
class Node1 {
  next?: this;
  value = 1;
  link(other: this): this {
    this.next = other;
    const self = this;
    other.value += self.value;
    return self;
  }
  last(): this {
    let at: this = this;
    while (at.next !== undefined) {
      at = at.next;
    }
    return at;
  }
  all(): this[] {
    return this.next === undefined ? [this] : [this, ...this.next.all()];
  }
}
class Named extends Node1 {
  constructor(readonly name: string) {
    super();
  }
  shout(): string {
    return `${this.name}!`;
  }
}
class Box<T> {
  constructor(readonly item: T) {}
  same(): this {
    return this;
  }
  pick(f: (box: this) => T): T {
    return f(this);
  }
}
export function run(): string {
  const a = new Named("a");
  const b = new Named("b").link(new Named("c"));
  a.link(b);
  const box = new Box("in").same();
  return `${a.last().shout()}${a.all().length}${b.value}${b.next?.name ?? ""}${box.item}${box.pick((x) => x.item)}`;
}
