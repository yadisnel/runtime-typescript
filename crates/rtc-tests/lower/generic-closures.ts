// A generic function inside another one, or held by a constant, has a copy per list of type arguments too.
const swap = <A, B>(pair: [A, B]): [B, A] => [pair[1], pair[0]];

export const last = function <T>(items: T[]): T | undefined {
  return items[items.length - 1];
};

function outer(base: number): string {
  let count = 0;
  const early = (): string => later("e") + later(2);
  function pick<T>(items: T[], at: number): T {
    count += 1;
    return items[(at + base) % items.length]!;
  }
  const later = <T>(value: T): string => `<${value}>`;
  const again = () => pick(["x", "y"], 0);
  const plain: (items: string[], at: number) => string = pick;
  return `${pick([1, 2, 3], 0)}${pick(["a", "b"], 1)}${again()}${plain(["p", "q"], 0)}${early()}${count}`;
}

function within<T>(value: T): T[] {
  const twice = <U>(first: U, second: T): [U, T, T] => [first, second, value];
  const [mark, ...rest] = twice("m", value);
  const [flag] = twice(true, value);
  return flag && mark === "m" ? [rest[0], rest[1]] : [];
}

function depth<T>(value: T, times: number): number {
  function down<U>(inner: U, left: number): number {
    return left === 0 ? 0 : 1 + down(inner, left - 1);
  }
  const up = function again<U>(inner: U, left: number): number {
    return left === 0 ? 0 : 1 + again(inner, left - 1);
  };
  return down(value, times) * 10 + up("u", times);
}

class Scale {
  constructor(readonly factor: number) {}
  apply(values: number[]): string {
    const each = <T>(value: number, wrap: (n: number) => T): T => wrap(value * this.factor);
    let out = "";
    for (const value of values) out += each(value, (n) => `${n}`) + (each(value, (n) => n > 3) ? "!" : "");
    return out;
  }
}

export function run(): string {
  const [text, count] = swap([1, "s"]);
  let out = `${text}${count + 1} ${last([1, 2])}${last(["z"])}${last<string>([])}`;
  out += ` ${outer(1)} ${within(4).length}${within("w")[1]}`;
  try {
    out += ` ${depth("d", 3)}`;
  } finally {
    const mark = <T>(value: T): T => value;
    out += mark("f") + mark(1);
  }
  return `${out} ${new Scale(2).apply([1, 2])}`;
}
