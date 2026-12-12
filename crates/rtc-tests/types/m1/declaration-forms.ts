// @filename: fn.ts
export default function make(): number {
  return "made";
}
// @filename: cls.ts
export default class Made {
  value: number = "v";
}
// @filename: expr.ts
const answer: number = 42;
export default answer;
// @filename: main.ts
import make from "./fn";
import Made from "./cls";
import answer from "./expr";
const made: string = make();
const instance: number = new Made();
const forty: string = answer;
declare const lists: number[] | string[];
for (const item of lists) {
  const narrow: boolean = item;
}
let target: number;
for (target of [1, 2]) {
}
const [one, two]: [number, string] = [1, 2];
const { size }: { size: number } = { size: "big" };
let pair: [number, number];
pair = [1, 2];
declare const soon: Promise<string>;
async function later(): Promise<number> {
  return await soon;
}
function guarded(): number {
  try {
    return 1;
  } catch {
    throw new Error("failed");
  } finally {
  }
}
label: {
  break label;
}
export { made, instance, forty, target, one, two, size, pair, later, guarded };
