class Point {
  x: number;
  y: number;
  constructor(x: number, y: number) {
    this.x = x;
    this.y = y;
  }
  length(): number {
    return Math.sqrt(this.x * this.x + this.y * this.y);
  }
  get sum(): number {
    return this.x + this.y;
  }
  static origin(): Point {
    return new Point(0, 0);
  }
}
const p = new Point(1, 2);
const n: string = p.length();
const s: number = p.sum;
p.z = 3;
const q = new Point(1);
const o: Point = Point.origin();
const wrong: Point = { x: 1 };
class Account {
  private balance = 0;
  protected owner: string;
  readonly id: number;
  constructor(owner: string, id: number) {
    this.owner = owner;
    this.id = id;
  }
  deposit(amount: number): void {
    this.balance += amount;
  }
}
const a = new Account("ada", 1);
a.balance;
a.owner;
a.id = 2;
class Unset {
  value: number;
}
abstract class Shape {
  abstract area(): number;
  describe(): string {
    return `area ${this.area()}`;
  }
}
const shape = new Shape();
class Square extends Shape {
  constructor(readonly side: number) {
    super();
  }
  override area(): number {
    return this.side * this.side;
  }
  describe(): string {
    return "square";
  }
}
class Circle extends Shape {}
const sq: Shape = new Square(2);
const area: string = sq.area();
class Late extends Shape {
  constructor() {
    this.ready = true;
    super();
  }
  ready = false;
  area(): number {
    return 0;
  }
}
export { p, n, s, q, o, wrong, a, Unset, shape, sq, area, Circle, Late };
