// The accessors of an object literal run at each read and write; the ones of a class and plain fields share its type.
interface Shape {
  readonly area: number;
}

interface Level {
  value: number;
}

class Square {
  constructor(private side: number) {}
  get area(): number {
    return this.side * this.side;
  }
}

function area(shape: Shape): number {
  return shape.area;
}

function raise(level: Level): number {
  level.value += 2;
  return level.value++;
}

function counter(): { value: string; readonly calls: number } {
  let kept = "none";
  let calls = 0;
  return {
    get value() {
      calls++;
      return kept;
    },
    set value(next: string) {
      kept = `<${next}>`;
    },
    get calls() {
      return calls;
    },
  };
}

export function run(): string {
  const text = counter();
  let out = text.value;
  text.value = "a";
  text.value += "b";
  out += ` ${text.value} ${text.calls}`;
  let side = 3;
  const square = {
    get area() {
      return side * side;
    },
  };
  out += `;${area(square)} ${area({ area: 7 })} ${area(new Square(2))}`;
  side = 4;
  const copy = { ...square, extra: 1 };
  side = 5;
  const { area: taken, ...rest } = copy;
  const { area: now } = square;
  out += `;${copy.area} ${square.area} ${taken} ${now} ${rest.extra}`;
  let kept = 0;
  const level: Level = {
    get value() {
      return kept;
    },
    set value(next) {
      kept = next * 10;
    },
  };
  out += `;${raise(level)} ${kept} ${raise({ value: 1 })}`;
  const mixed = { 1: "one", get last() { return "z"; }, first: "a" };
  out += `;${Object.keys(mixed).join()} ${Object.values(mixed).join()} ${Object.keys(text).join()}`;
  return out;
}
