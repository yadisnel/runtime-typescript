const early: string = new Box<number>(1).first();
const list: string = new Box("a").all();
class Box<T> {
  constructor(readonly item: T) {}
  use() { const n: number = this.all(); return n; }
  all() { return [this.item]; }
  first() { return this.item; }
  me() { return this; }
}
class Sub extends Box<boolean> {
  more() { return this.first(); }
  chain() { const s: Sub = this.me(); return s; }
}
const more: string = new Sub(true).more();
const late: string = new Sub(true).first();
interface HasFirst { first(): string }
function take(h: HasFirst) { return h.first(); }
take(new Late());
class Late { first() { return 1; } }
const E = class { early() { const s: string = this.after(); return s; } after() { return 1; } };
export { early, list, more, late, E };
