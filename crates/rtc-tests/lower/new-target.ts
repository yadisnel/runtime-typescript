// `new.target` is the class of the object under construction (003 contracts/strict-rules.md), in the constructor of each
// of its superclasses and in an arrow of one.
class Base {
  readonly made: string;
  readonly exact: boolean;
  constructor() {
    this.made = new.target.name;
    const test = (): boolean => new.target === Base;
    this.exact = test();
  }
}

class Middle extends Base {
  readonly own: string;
  constructor(label: string) {
    const before = new.target.name;
    super();
    this.own = label + before;
  }
}

class Last extends Middle {
  constructor() {
    super("last:");
  }
}

class Other extends Base {}

class Shape {
  constructor(readonly sides: number) {
    if (new.target === Shape) {
      throw new Error("Shape is abstract");
    }
  }
}

class Square extends Shape {
  constructor() {
    super(4);
  }
}

class Alone {
  readonly name = "x";
  readonly label: string;
  constructor(a: number, b: number) {
    this.label = `${new.target.name}${new.target.length}${a + b}${new.target !== Alone}`;
  }
}

export function run(): string {
  const all = [new Base(), new Middle("m:"), new Last(), new Other()];
  let out = "";
  for (const one of all) {
    out += `${one.made} ${one.exact};`;
  }
  out += `${new Middle("m:").own} ${new Last().own};${new Square().sides} `;
  try {
    new Shape(3);
  } catch (error) {
    out += error instanceof Error ? error.message : "other";
  }
  return `${out};${new Alone(1, 2).label}`;
}
