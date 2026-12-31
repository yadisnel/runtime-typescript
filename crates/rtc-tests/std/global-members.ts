// The members of the globals that rt builds into the compiler, taken out with a pattern or read as values.
const { abs, max: largest } = Math;
const { parse } = JSON;
export const { PI } = Math;

const isList = Array.isArray;
const names: (value: object) => string[] = Object.keys;
const tools = { abs: Math.abs, isWhole: Number.isInteger, names: Object.keys };

function sized(value: object | null): number {
  return Object.keys(Object(value)).length;
}

export function run(): string {
  const { log, error } = console;
  const { keys, hasOwn } = Object;
  const empty = new Object();
  return [
    abs(-2),
    largest(1, 3),
    parse("[4]"),
    PI === Math.PI,
    isList([1]),
    isList("a"),
    names({ a: 1, b: 2 }).join(),
    tools.abs(-3),
    tools.isWhole(1.5),
    tools.names({ c: 1 }).join(),
    keys({ d: 1 }).join(),
    hasOwn({ e: 1 }, "e"),
    typeof log,
    typeof error,
    typeof empty,
    Object.keys(empty).length,
    empty instanceof Object,
    sized({ f: 1 }),
    sized(null),
    [[1], "a"].map(Array.isArray).join(),
    [1, 1.5].filter(Number.isInteger).join(),
  ].join("\n");
}
