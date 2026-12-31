// What goes to another core with an object that a wider type let in: the copy has the shape of the object that is there,
// and the code that reads it on the other core, or once it is back, asks for it.
// @requests: 3
import { mapCores, submitTo } from "rt:core";

// The tests run on one core that says it is two: what goes to the core 1 is copied and comes back to the same core.
const OTHER = 1;

type A = { x: number };
type B = { y: string; z: number };
type Word = { x: string };
type Deep = { x: { deep: string } };

function numbers(): { d: A } {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | B } = narrow;
  wide.d = { y: "y".repeat(3), z: 1 };
  return narrow;
}

function words(): Word[] {
  const narrow: Word[] = [{ x: "a" }];
  const wide: (Word | Deep)[] = narrow;
  wide.push({ x: { deep: "deep".repeat(3) } });
  return narrow;
}

function named(): Map<string, Word> {
  const narrow = new Map<string, Word>([["a", { x: "a" }]]);
  const wide: Map<string, Word | Deep> = narrow;
  wide.set("b", { x: { deep: "deep".repeat(3) } });
  return narrow;
}

async function attempt(name: string, action: () => Promise<unknown>): Promise<string> {
  try {
    return `${name} ${String(await action())}`;
  } catch (error) {
    return `${name} ${error instanceof TypeError ? "TypeError" : "another error"}`;
  }
}

export async function run(): Promise<string> {
  const lines = [
    await attempt("captured", () => {
      const held = numbers();
      return submitTo(OTHER, () => held.d.x);
    }),
    await attempt("captured-list", () => {
      const held = words();
      return submitTo(OTHER, () => held.map((one) => one.x.length).join());
    }),
    await attempt("captured-map", () => {
      const held = named();
      return submitTo(OTHER, () => held.get("b")?.x.length);
    }),
    await attempt("result", async () => (await submitTo(OTHER, numbers)).d.x),
    await attempt("result-list", async () => (await submitTo(OTHER, words))[1]?.x.length),
    await attempt("result-map", async () => (await submitTo(OTHER, named)).get("b")?.x.length),
    await attempt("every-core", async () => (await mapCores(numbers)).map((one) => one.d.x).join()),
    await attempt("foreseen", async () => (await submitTo(OTHER, words))[0]?.x),
  ];
  return lines.join("\n");
}
