// The members of an array, with the places from the end, the empty ones and the order of the calls.

const log: string[] = [];

function numbers(): number[] {
  return [5, -1, 3, 10, 2, 3, NaN, -0];
}

function changed(change: (list: number[]) => unknown): string {
  const list = numbers();
  const given = change(list);
  return `${JSON.stringify(given)} ${list.join()} ${list.length}`;
}

interface Person {
  name: string;
  age: number;
}

const PEOPLE: Person[] = [
  { name: "Eva", age: 30 },
  { name: "Ana", age: 25 },
  { name: "Luz", age: 30 },
  { name: "Ivo", age: 25 },
];

export function run(): string {
  const lines = [
    changed((list) => list.splice(1, 2)),
    changed((list) => list.splice(-2, 1, 7, 8, 9)),
    changed((list) => list.splice(3)),
    changed((list) => list.push(1, 2)),
    changed((list) => list.unshift(1, 2)),
    changed((list) => list.pop()),
    changed((list) => list.shift()),
    changed((list) => list.reverse().length),
    changed((list) => list.sort().length),
    // The order with a `NaN` in it is of each engine.
    changed((list) => list.sort((a, b) => (Number.isNaN(a) ? 1 : Number.isNaN(b) ? -1 : a - b)).length),
    changed((list) => list.fill(0, 2, -2).length),
    changed((list) => list.copyWithin(0, 4).length),
    changed((list) => list.with(-1, 4)),
    changed((list) => list.toSpliced(1, 1, 6)),
    changed((list) => list.filter((value) => !Number.isNaN(value)).toSorted((a, b) => b - a)),
    changed((list) => list.toReversed()),
  ];
  const list = numbers();
  lines.push(`${list.indexOf(3)} ${list.lastIndexOf(3)} ${list.indexOf(NaN)} ${list.includes(NaN)} ${list.at(-3)}`);
  lines.push(`${list.find((x) => x > 5)} ${list.findIndex((x) => x > 50)} ${list.findLast((x) => x === 3)}`);
  lines.push(`${list.some((x) => x < 0)} ${list.every((x) => x < 11)} ${list.slice(-3, -1).join()}`);
  lines.push(String(list.reduce((a, b) => a + b)), list.reduceRight((text, x) => `${text}${x};`, ""));
  lines.push(JSON.stringify([[1, [2]], [3]].flat()), [1, 2, 3].flatMap((x) => [x, x * x]).join());
  lines.push(PEOPLE.toSorted((a, b) => a.age - b.age).map(({ name }) => name).join());
  const groups = Map.groupBy(PEOPLE, ({ age }) => String(age));
  lines.push([...groups].map(([age, all]) => `${age}:${all.map(({ name }) => name).join("+")}`).join());
  [3, 1, 2].sort((a, b) => {
    log.push(`${typeof a}${typeof b}`);
    return a - b;
  });
  lines.push(String(new Set(log).size), Array.from("héy", (letter, at) => letter + at).join(), Array.of(1, 2).join("-"));
  lines.push(["b", undefined, "a", null].map(String).sort().join(), `${[1, [2, [null, 3]], undefined]}`);
  return lines.join("\n");
}

console.log(run());
