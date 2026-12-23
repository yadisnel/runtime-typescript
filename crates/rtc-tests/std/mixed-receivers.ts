class Box {
  readonly pushed: number[] = [];

  constructor(readonly length: number) {}

  slice(from: number): Box {
    return new Box(this.length - from);
  }

  includes(value: string): boolean {
    return value === "box";
  }

  indexOf(value: string): number {
    return value.length;
  }

  concat(...others: string[]): string {
    return `box with ${others.length}`;
  }

  push(value: number): number {
    this.pushed.push(value);
    return -value;
  }

  forEach(each: (value: string) => void): void {
    each("box");
  }

  toString(): string {
    return `box ${this.length}`;
  }
}

const log: string[] = [];

function noted<T>(value: T, name: string): T {
  log.push(name);
  return value;
}

function cut(value: string | string[] | Box): string {
  const rest = noted(value, "receiver").slice(noted(1, "argument"));
  return `${rest} ${value.includes("b")} ${value.indexOf("b")} ${value.length}`;
}

function maybe(value: string | Box | undefined): string {
  return `${value?.includes("box")} ${value?.slice(1)} ${value?.toString()}`;
}

function kept<T extends string | Box>(value: T): string {
  return `${value.includes("x")}`;
}

function put(target: number[] | Box): string {
  const given = target.push(7);
  return `${given} ${target instanceof Box ? target.pushed.join() : target.join()}`;
}

function each(target: string[] | Box): string {
  const seen: string[] = [];
  const given = target.forEach((value) => {
    seen.push(value);
  });
  return `${seen.join()} ${given}`;
}

function joined(value: string | Box): string {
  return `${value.concat("x", "y")} ${value.concat()}`;
}

function shown(value: number | boolean | bigint | Box | string[]): string {
  return value.toString();
}

export function run(): string {
  const list = ["a", "b"];
  const texts = [
    cut("abc"),
    cut(list),
    cut(new Box(4)),
    maybe("a box"),
    maybe(new Box(3)),
    maybe(undefined),
    kept("x"),
    kept(new Box(1)),
    put([1]),
    put(new Box(1)),
    each(list),
    each(new Box(1)),
    joined("a"),
    joined(new Box(1)),
    shown(1.5),
    shown(true),
    shown(7n),
    shown(new Box(2)),
    shown(list),
    log.join(),
  ];
  return texts.join("|");
}
