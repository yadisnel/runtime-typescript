// `this` as a type: what a member gives is the type of the object it is read from.
class Builder {
  protected parts: string[] = [];
  add(part: string): this {
    this.parts.push(part);
    return this;
  }
  twice(part: string): this {
    return this.add(part).add(part);
  }
  chained(part: string): this {
    const self = this;
    return part === "" ? self : (self.add(part) satisfies Builder)!;
  }
  inferred() {
    return this;
  }
  maybe(on: boolean) {
    if (on) {
      return this;
    }
    return null;
  }
  wrong(): this {
    return new Builder();
  }
  same(other: this): boolean {
    return other.parts === this.parts;
  }
  fresh() {
    return new Builder();
  }
}
class Page extends Builder {
  title = "t";
  named(title: string): this {
    this.title = title;
    return super.add(title);
  }
}
const page = new Page().add("a").twice("b").chained("c").named("d");
const title: string = page.title + page.inferred().title + (page.maybe(true)?.title ?? "");
const wrong: number = page.add("x").title;
const notPage = page.fresh().title;
const same = page.same(new Builder());
interface Linked {
  next(): this | undefined;
  link(other: this): this;
}
interface Named extends Linked {
  name: string;
}
declare const named: Named;
const text: string = named.link(named).name + (named.next()?.name ?? "");
const number: number = named.link(named).name;
class Chain implements Linked {
  value = 1;
  next(): this | undefined {
    return undefined;
  }
  link(other: this): this {
    return other;
  }
}
class NotLinked implements Linked {
  next(): this | undefined {
    return this;
  }
  link(other: Linked): Linked {
    return other;
  }
}
const linked: Linked = new Chain();
const chained: number = new Chain().link(new Chain()).value;
class List<T> {
  items: T[] = [];
  push(...items: T[]): this {
    this.items.push(...items);
    return this;
  }
}
class Numbers extends List<number> {
  sum(): number {
    return this.items.length;
  }
}
const sum: number = new Numbers().push(1, 2).push(3).sum();
const badItem = new Numbers().push("x");
const items: string = new List<number>().push(1).items[0];
function build<B extends Builder>(builder: B): B {
  return builder.add("z").inferred();
}
const built: string = build(page).title;
export { title, wrong, notPage, same, text, number, linked, chained, NotLinked, sum, badItem, items, built };
