// milestone: M1
interface Shape {
  area(): number;
}

abstract class Base implements Shape {
  static count = 0;
  static {
    Base.count = 100;
  }
  #id: number;
  protected readonly kind: string;
  private secret = "hidden";
  constructor(kind: string) {
    this.kind = kind;
    Base.count++;
    this.#id = Base.count;
  }
  abstract area(): number;
  get id(): number {
    return this.#id;
  }
  describe(): string {
    return `${this.kind}#${this.#id} ${this.area().toFixed(2)} ${this.secret.length}`;
  }
}

class Circle extends Base {
  constructor(private readonly radius: number) {
    super("circle");
  }
  area(): number {
    return Math.PI * this.radius * this.radius;
  }
}

class Square extends Base {
  #side = 0;
  constructor(side: number) {
    super("square");
    this.side = side;
  }
  set side(value: number) {
    this.#side = Math.abs(value);
  }
  get side(): number {
    return this.#side;
  }
  area(): number {
    return this.side * this.side;
  }
  override describe(): string {
    return `${super.describe()} side=${this.side}`;
  }
}

function main(): void {
  const shapes: Shape[] = [new Circle(1), new Square(-3)];
  for (const s of shapes) {
    console.log(s instanceof Base ? s.describe() : "unknown");
  }
  console.log(Base.count);
}

main();
