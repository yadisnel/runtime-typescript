// Reads by index of a value of a type with an index signature by number: a list, or an object with places.
interface First {
  0: string;
}

class Named {
  constructor(readonly name: string) {}
}

class Longer extends Named {
  constructor(name: string) {
    super(`${name}+`);
  }
}

function second<T>(list: ArrayLike<T>): T | undefined {
  return list[1];
}

function at<T>(list: ArrayLike<T>, index: number): T | undefined {
  return list[index];
}

function all(list: ArrayLike<number | string>): string {
  let out = `${list.length}:`;
  for (let index = -1; index <= list.length; index += 1) {
    out += ` ${list[index]}`;
  }
  return `${out} ${list[0.5]}`;
}

function places(list: ArrayLike<string>): string {
  return `${list[0]}${list[2] ?? "-"}${list["1"]}${list.length}`;
}

function first(value: First): string {
  return value[0];
}

function maybe(list: ArrayLike<number> | undefined, index: number): string {
  return `${list?.[index]} ${list?.[0]}`;
}

function either(list: ArrayLike<number> | string, index: number): string {
  return `${list[index]} ${list[0]}`;
}

function called(list: ArrayLike<() => number>, index: number): number {
  return list[index]?.() ?? -1;
}

function start({ 0: head, length }: ArrayLike<number>): string {
  return `${head} ${length}`;
}

function grown(items: number[]): string {
  const list: ArrayLike<number> = items;
  const before = list[2];
  items.push(9);
  return `${before} ${list[2]}`;
}

export function run(): string {
  const list: ArrayLike<number> = [5, 6];
  const object: ArrayLike<number> = { length: 3, 0: 7, 2: 8 };
  const pair: [number, string] = [1, "a"];
  const people: Longer[] = [new Longer("a"), new Longer("b")];
  const nested: ArrayLike<number[]> = [[1, 2], [3]];
  const lines = [
    `${list.length} ${list[0]} ${list[1]} ${list[2]}`,
    `${object[0]} ${object[1]} ${object[2]} ${second(object)} ${at(object, 2)} ${at(object, 3)}`,
    `${second([1, 2])} ${second(["x", "y"])} ${second<number | string>(pair)} ${at(["x"], 4)}`,
    all([1, 2]),
    all(["a"]),
    all(pair),
    all({ length: 2, 0: 1, 1: "b" }),
    places(["p", "q", "r"]),
    places({ length: 2, 0: "s", 1: "t" }),
    first(["u"]),
    first({ 0: "v" }),
    `${second<Named>(people)?.name} ${at<Named>(people, 0)?.name}`,
    `${nested[0]?.length} ${at(nested, 1)?.[0]}`,
    `${maybe([4], 0)} ${maybe(undefined, 0)} ${maybe(object, 2)}`,
    `${either([4, 5], 1)} ${either("ab", 1)} ${either(object, 2)}`,
    `${called([() => 1, () => 2], 1)} ${called([], 0)}`,
    `${start([3, 4])} ${start(object)}`,
    grown([1, 2]),
  ];
  return lines.join("\n");
}
