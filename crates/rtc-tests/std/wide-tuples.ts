// A tuple holds its elements as its type says, so reading one through a wider type throws instead of reading its memory
// in another way (JD-081).
interface Wide {
  readonly pair: readonly [string | number, string];
  readonly maybe?: readonly [string | number, string] | undefined;
}

function tried(text: () => string): string {
  try {
    return text();
  } catch (error) {
    return error instanceof Error ? error.message : "";
  }
}
function first(all: Wide): string {
  return `${all.pair[0]}${all.pair[1]}`;
}
function second(all: Wide): string {
  return all.maybe === undefined ? "none" : `${all.maybe[0]}${all.maybe[1]}`;
}
function byHand(all: ReadonlyMap<string | number, string>): string {
  const steps = all[Symbol.iterator]();
  let text = "";
  for (let step = steps.next(); step.done !== true; step = steps.next()) text += `${step.value[0]}${step.value[1]}`;
  return text;
}
function byLoop(all: ReadonlyMap<string | number, string>): string {
  let text = "";
  for (const [key, value] of all) text += `${key}${value}`;
  return text;
}

const wide: { pair: [string | number, string]; maybe?: [string | number, string] } = { pair: ["x", "b"], maybe: [2, "c"] };
const narrow: { pair: [number, string]; maybe?: [number, string] } = { pair: [1, "a"], maybe: [2, "c"] };
const without: { pair: [string | number, string] } = { pair: [3, "d"] };
const ages = new Map<number, string>([[1, "a"]]);
const names = new Map<string | number, string>([["x", "b"]]);

export function run(): string {
  return [
    tried(() => first(wide)),
    tried(() => first(narrow)),
    tried(() => second(wide)),
    tried(() => second(narrow)),
    tried(() => second(without)),
    tried(() => byHand(names)),
    tried(() => byHand(ages)),
    tried(() => byLoop(names)),
    tried(() => byLoop(ages)),
  ].join("\n");
}
