class Point {
  constructor(
    readonly x: number,
    readonly y: number,
  ) {}
  toString(): string {
    return `(${this.x};${this.y})`;
  }
}

class Labelled extends Point {
  override toString(): string {
    return `L${super.toString()}`;
  }
}

function pair(): [number, string] {
  return [1, "two"];
}

export function run(): string {
  const numbers = [3, 20, 100, 1];
  const maybe: (number | null | undefined)[] = [1, null, undefined, 4];
  const nested = [[1, 2], [], [3]];
  const points: Point[] = [new Point(1, 2), new Labelled(3, 4)];
  let out = `${numbers.join()} ${numbers.join(" - ")} ${maybe.join("|")} ${nested.join(";")} ${points.join(" ")}\n`;
  out += `${numbers.toString()} ${numbers} ${nested} ${pair()} ${points[1]}\n`;
  out += `${[true, false].join()} ${["a"].join("x")}[${[].join()}]\n`;
  out += `${numbers.toSorted()} ${numbers} ${numbers.sort()} ${numbers}\n`;
  out += `${["b", undefined, "a", "C", "\u{1F600}", "\uffff"].sort().join()} ${maybe.toSorted()}\n`;
  out += `${[1, 2].concat([3], 4, [5, 6]).join()} ${numbers.concat().length}\n`;
  const deep = [1, [2, [3, [4]]]];
  out += `${nested.flat()} ${[[["a"], ["b"]], [["c"]]].flat().length} ${deep.flat(2).length} ${deep.flat(0).length}\n`;
  out += `${numbers.flatMap((n) => [n, n + 1])} ${numbers.flatMap((n) => (n > 5 ? [n, "big"] : n)).join(" ")}\n`;
  out += `${new RangeError("far")} ${[new Error("one"), new TypeError("two")]}`;
  return out;
}
