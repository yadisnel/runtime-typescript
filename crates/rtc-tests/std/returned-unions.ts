// What a function without a return type gives keeps its literals where a union of them is asked for, and a variable that
// takes one of them holds any value of the wide type.
type Side = "left" | "right";
type Step = 0 | 1 | -1;
type Named = { name: string };
enum Level { Low, High }

const side = (left: boolean) => (left ? "left" : "right");
function pick(at: number) {
  if (at < 0) return "left";
  if (at > 0) return "right";
  return null;
}
function step(at: number) {
  switch (Math.sign(at)) {
    case 1: return 1;
    case -1: return -1;
    default: return 0;
  }
}
function maybe(on: boolean) {
  if (on) return true;
  return;
}
const mixed = (at: number) => (at === 0 ? "none" : at === 1 ? { name: "one" } : at);
const later = async (left: boolean) => {
  await null;
  return left ? "left" : "right";
};
function* ways(count: number) {
  for (let at = 0; at < count; at += 1) yield at % 2 === 0 ? "left" : "right";
}
const one = () => "a";
const level = () => Level.High;

class Turn {
  constructor(private readonly at: number) {}
  side() { return this.at < 0 ? "left" : "right"; }
  get way() { return this.at === 0 ? "still" : "moving"; }
}

function told(way: Side): string {
  return way === "left" ? "<" : ">";
}
function sum(steps: Step[]): number {
  return steps.reduce((total: number, next) => total + next, 0);
}
function name(value: "none" | Named | number): string {
  if (typeof value === "string") return value;
  return typeof value === "number" ? value.toFixed(1) : value.name;
}

export async function run(): Promise<string> {
  const out: string[] = [];
  out.push(told(side(true)) + told(side(false)));
  out.push([-2, 0, 2].map((at) => told(pick(at) ?? "left")).join(""));
  out.push(String(sum([step(-7), step(0), step(3), step(9)])));
  out.push(`${maybe(true)} ${maybe(false)}`);
  out.push([0, 1, 2].map((at) => name(mixed(at))).join(" "));
  const waited: Side = await later(false);
  out.push(told(waited));
  let every = "";
  for (const way of ways(3)) every += told(way);
  out.push(every);
  const turn = new Turn(-1);
  const way: "still" | "moving" = turn.way;
  out.push(told(turn.side()) + way);

  let wide = side(true);
  wide = `${wide} and more`;
  let count = step(5);
  count += 41;
  let letter = one();
  letter += "b";
  let high = level();
  high = Level.Low;
  const list = [1, 2].map((at) => (at > 1 ? "a" : "b"));
  let first = list[0] ?? "c";
  first += "!";
  out.push(wide, String(count), letter, String(high), list.join(""), first);
  return out.join("\n");
}
