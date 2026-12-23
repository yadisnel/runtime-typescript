// A rest parameter whose type is a tuple takes one argument for each element.
function applied<A extends unknown[], R>(f: (...args: A) => R, ...args: A): R {
  return f(...args);
}

function pair(...values: [number, string]): string {
  const [count, name] = values;
  return `${count}${name}${values.length}`;
}

class Point {
  readonly kept: [number, { name: string }];

  constructor(...values: [number, { name: string }]) {
    this.kept = values;
  }

  moved(...by: [number, number]): number {
    return this.kept[0] + by[0] * by[1];
  }
}

function all(...values: number[]): number {
  return values.reduce((sum, value) => sum + value, 0);
}

export function run(): string {
  const out: string[] = [];
  out.push(applied((a: number, b: string) => b + a, 1, "x"));
  out.push(`${applied((a: number) => a + 1, 1)}`);
  out.push(`${applied(() => "none")}`);
  out.push(`${applied(all, 1, 2, 3)}`);
  out.push(pair(2, "y"));
  const both: [number, string] = [3, "z"];
  out.push(pair(...both));
  out.push(applied(pair, 4, "w"));
  const wanted: (...args: [number, number]) => number = (a, b) => a - b;
  out.push(`${wanted(5, 3)}`);
  const list = (...args: [number, number]): string => `${args[0]}+${args[1]}`;
  out.push(list(6, 7));
  const point = new Point(8, { name: "p" });
  out.push(`${point.kept[1].name}${point.moved(2, 3)}`);
  return out.join(" ");
}
