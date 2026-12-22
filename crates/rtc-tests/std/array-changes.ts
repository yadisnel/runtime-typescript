// The members that change an array or make another, written in std/lang.
class Item {
  constructor(readonly name: string, readonly rank: number) {}
}

function shown<T>(values: readonly T[], text: (value: T) => string): string {
  let out = "[";
  values.forEach((value, index) => {
    out += index === 0 ? text(value) : `,${text(value)}`;
  });
  return `${out}]`;
}

const digits = (value: number): string => `${value}`;

export function run(): string {
  const lines: string[] = [];
  const show = (...parts: string[]): void => {
    let line = "";
    for (const part of parts) {
      line += `${part} `;
    }
    lines.push(line);
  };
  const values = [4, 1, 3];
  show(shown(values.map((value, index) => value * 10 + index), digits), shown(values.map((v) => `<${v}>`), (v) => v));
  show(`${values.includes(3)}`, `${values.includes(3, 3)}`, `${[NaN].includes(NaN)}`, `${[NaN].indexOf(NaN)}`);
  show(`${[1, 2, 1].indexOf(1, 1)}`, `${[1, 2, 1].lastIndexOf(1)}`, `${[1, 2, 1].lastIndexOf(1, -2)}`);
  show(`${[1, 2, 1].lastIndexOf(1, -9)}`, `${[1, 2, 1].indexOf(2, -1)}`, `${[1, 2, 1].lastIndexOf(1, 7)}`);
  show(`${values.reduce((sum, value) => sum + value, 0)}`);
  show(values.reduce((text, value) => `${text}${value}`, ""), values.reduceRight((text, v) => `${text}${v}`, "-"));
  show(`${values.some((v) => v === 1)}`, `${values.some((v) => v > 9)}`);

  const queue = [1, 2, 3, 4, 5];
  show(`${queue.pop() ?? -1}`, `${queue.shift() ?? -1}`, `${queue.unshift(8, 9)}`, shown(queue, digits));
  show(shown(queue.splice(1, 2, 70, 71, 72), digits), shown(queue, digits));
  show(shown(queue.splice(-2), digits), shown(queue, digits), shown(queue.splice(1, -4, 6), digits));
  show(shown(queue, digits), shown(queue.reverse(), digits), shown(queue.toReversed(), digits), shown(queue, digits));
  show(shown(queue.slice(1), digits), shown(queue.slice(-2, -1), digits), shown(queue.slice(), digits));
  show(shown(queue.toSpliced(1, 1), digits), shown(queue.toSpliced(2), digits));
  const empty: number[] = [];
  show(`${empty.pop() ?? -1}`, `${empty.shift() ?? -1}`, `${empty.length}`);

  const items = [new Item("b", 2), new Item("a", 1), new Item("c", 2), new Item("d", 1), new Item("e", 0)];
  show(shown(items.toSorted((a, b) => a.rank - b.rank), (item) => item.name), shown(items, (item) => item.name));
  show(shown(items.sort((a, b) => b.rank - a.rank), (item) => item.name), shown(items, (item) => item.name));
  const holes = [3, undefined, 1, undefined, 2];
  show(shown(holes.toSorted((a, b) => (a ?? 0) - (b ?? 0)), (value) => `${value ?? "none"}`));
  let out = "";
  for (const line of lines) {
    out += `${line}\n`;
  }
  return out;
}
