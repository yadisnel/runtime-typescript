class Box<T> {
  value: T;
  label!: string;
  private count = 0;
  constructor(...items) {
    this.count = items.length;
  }
  get size(): number {
    return this.count;
  }
  set size(n) {
    this.count = n;
  }
  set loose(v) {}
  peek(): T;
}
class Base {
  constructor(readonly name: string) {}
  greet(): string {
    return this.name;
  }
}
class Child extends Base {
  constructor(name: string) {
    const early = () => this.name;
    super(this.name);
    early();
  }
  override greet(): string {
    return `child ${super.greet()}`;
  }
  extra(): number {
    return this.name;
  }
}
function pick(x: Base | string): string {
  if (x instanceof Base) {
    return x.greet();
  }
  return x;
}
const box = new Box<number>(1, 2);
const n: string = box.size;
export { box, n, Child, pick };
