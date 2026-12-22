// Classes written as expressions, and classes and constructors as values.

const Point = class {
  constructor(
    public x: number,
    public y: number,
  ) {}
  sum(): number {
    return this.x + this.y;
  }
};

const Tree = class Node {
  readonly children: Node[] = [];
  constructor(readonly name: string) {}
  add(name: string): Node {
    const child = new Node(name);
    this.children.push(child);
    return child;
  }
  text(): string {
    let out = this.name;
    for (const child of this.children) {
      out += `(${child.text()})`;
    }
    return out;
  }
};

class Animal {
  constructor(readonly name: string) {}
  speak(): string {
    return `${this.name} speaks`;
  }
}

class Dog extends Animal {
  override speak(): string {
    return `${super.speak()} woof`;
  }
}

function make(kind: new (name: string) => Animal, name: string): Animal {
  return new kind(name);
}

function local(suffix: string): string {
  const Tag = class {
    constructor(readonly text: string) {}
    full(): string {
      return this.text + suffix;
    }
  };
  const make = (kind: new (text: string) => { full(): string }) => new kind("t").full();
  return new Tag("tag").full() + make(Tag);
}

export function run(): string {
  const root = new Tree("root");
  root.add("a").add("b");
  root.add("c");
  const kinds: (new (name: string) => Animal)[] = [Animal, Dog];
  let out = `${new Point(1, 2).sum()} ${root.text()} ${local("!")} ${local("?")}\n`;
  for (const kind of kinds) {
    const made = make(kind, "rex");
    out += `${made.speak()} ${made instanceof Dog}\n`;
  }
  return out;
}
