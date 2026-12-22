// Unions of several types of array: `flat`, `concat`, `flatMap` and `join` tell the arrays by their header, also after
// a collection.
interface Point {
  x: number;
  y: number;
}

interface Holder {
  items: number[] | string[];
  other: Point[] | string[] | null;
}

type Either = number[] | string[];

function pick(numbers: boolean): Either {
  return numbers ? [1, 2, 3] : ["a", "b"];
}

function text(values: readonly (number | string)[]): string {
  let out = "";
  for (const value of values) {
    out += typeof value === "number" ? `${value + 1} ` : `${value.toUpperCase()} `;
  }
  return out;
}

function points(values: readonly (Point | string | null)[]): string {
  let out = "";
  for (const value of values) {
    if (value === null) {
      out += "null ";
    } else {
      out += typeof value === "string" ? `${value} ` : `${value.x + value.y} `;
    }
  }
  return out;
}

function shown(holder: Holder): string {
  return `${text([holder.items].flat())}| ${points([holder.other].flat())}`;
}

/** Makes enough strings for several collections. */
function churn(rounds: number): number {
  let length = 0;
  for (let i = 0; i < rounds; i += 1) {
    const parts = [`${i}`, `${i + 1}`];
    length += parts.length;
  }
  return length;
}

export function run(): string {
  const noNumbers: number[] = [];
  const noPoints: Point[] = [];
  const kept: Either[] = [pick(true), pick(false), noNumbers, "x,y".split(",")];
  const general: (number | string | Either)[] = [7, "t", [8, 9], ["u"], pick(false)];
  const groups: (Point[] | string[] | null)[] = [[{ x: 1, y: 2 }], ["p"], null, noPoints];
  const nested: (number[][] | number[])[] = [[[1, 2], [3]], [4, 5]];
  const holder: Holder = { items: pick(false), other: [{ x: 3, y: 4 }] };
  const churned = churn(20000);
  let out = `${text(kept.flat())}| ${text(general.flat())}| ${points(groups.flat())}| ${nested.flat(2).join("+")} `;
  out += `| ${shown(holder)}`;
  holder.items = pick(true);
  holder.other = ["late"];
  out += `| ${shown(holder)}| ${churned} `;
  out += `| ${kept.join(";")} | ${text([true, false].map((numbers) => pick(numbers)).flat())}`;
  return out;
}
