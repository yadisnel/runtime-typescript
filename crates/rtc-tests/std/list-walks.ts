// Loops over the iterators of an array: what the program adds while it goes over it is seen, as in JavaScript.
interface Named {
  name: string;
}

function pairs(names: readonly string[]): string {
  const out: string[] = [];
  for (const [at, name] of names.entries()) {
    out.push(`${at}=${name}`);
  }
  return out.join(" ");
}

function growing(): string {
  const list = [1, 2, 3];
  const seen: number[] = [];
  for (const value of list.values()) {
    seen.push(value);
    if (list.length < 5) {
      list.push(value * 10);
    }
  }
  for (const [at, value] of list.entries()) {
    if (at === 1) {
      list.length = 3;
    }
    seen.push(at + value);
  }
  return seen.join(" ");
}

function kept(): string {
  const makers: (() => string)[] = [];
  for (const [at, { name }] of [{ name: "a" }, { name: "b" }].entries()) {
    makers.push(() => `${name}${at}`);
  }
  return makers.map((make) => make()).join(" ");
}

function assigned(): string {
  let at = -1;
  let name = "";
  for ([at, name] of ["x", "y", "z"].entries()) {
    if (name === "y") {
      break;
    }
  }
  return `${at} ${name}`;
}

function nested(rows: number[][]): number {
  let total = 0;
  outer: for (const [row, cells] of rows.entries()) {
    for (const [column, cell] of cells.entries()) {
      if (cell < 0) {
        continue outer;
      }
      total += row * 100 + column * 10 + cell;
    }
  }
  return total;
}

function parts(list: readonly (Named | undefined)[]): string {
  const out: string[] = [];
  for (const [at] of list.entries()) {
    out.push(`${at}`);
  }
  for (const [, one = { name: "none" }] of list.entries()) {
    out.push(one.name);
  }
  for (const at of list.keys()) {
    out.push(`${at * 2}`);
  }
  for (const pair of list.entries()) {
    out.push(`${pair.length}`);
  }
  return out.join(" ");
}

function once(): string {
  let calls = 0;
  const list = (): string[] => {
    calls += 1;
    return ["a", "b"];
  };
  let text = "";
  for (const value of list().values()) {
    text += value;
  }
  return `${text} ${calls}`;
}

export function run(): string {
  return [
    pairs(["a", "b"]),
    pairs([]),
    growing(),
    kept(),
    assigned(),
    `${nested([[1, 2], [3, -1, 4], [5]])}`,
    parts([{ name: "a" }, undefined]),
    once(),
  ].join("\n");
}
