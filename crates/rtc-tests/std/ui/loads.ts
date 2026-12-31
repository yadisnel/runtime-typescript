// The server writes an island that loads a module, and runs nothing of the module.
// @filename: main.ts
import { renderToString } from "rt:ui";
import { load, page, shout } from "./page.tsx";

export async function run(): Promise<string> {
  const lines = [await renderToString(page())];
  for (const call of [() => load(1), () => shout("a")]) {
    try {
      lines.push(await call());
    } catch (error) {
      lines.push(error instanceof Error ? error.message : "no error");
    }
  }
  return lines.join("\n");
}
// @filename: page.tsx
import { type JSX, onCleanup, onMount, signal } from "rt:ui";

import type { Chart } from "./chart.ts";
import { twice } from "./plain.ts";

export async function load(size: number): Promise<string> {
  const { Chart, largest, version } = await import("./chart.ts");
  const chart = new Chart(twice(size));
  return `${chart.draw()} ${largest([1, 2])} ${version}`;
}

export const shout = (text: string): Promise<string> => import("./chart.ts").then((chart) => chart.default(text));

function Drawn(props: { size: number }): JSX.Element {
  const [text, setText] = signal("none");
  let chart: Chart | undefined;
  const start = async (): Promise<void> => {
    const module = await import("./chart.ts");
    chart = new module.Chart(props.size);
    setText(chart.draw());
  };
  onMount(() => {
    void start();
  });
  onCleanup(() => chart?.close());
  return <button onClick={async () => setText(await load(props.size))}>{text()}</button>;
}

export function page(): JSX.Element {
  return <Drawn size={2} />;
}
// @filename: plain.ts
export function twice(value: number): number {
  return value * 2;
}
// @filename: chart.ts
import { twice } from "./plain.ts";

throw new Error("the server runs the module");

export const version = twice(2);

export function largest<T extends number>(all: T[]): number {
  return Math.max(...all);
}

export class Chart {
  #size: number;
  constructor(size: number) {
    this.#size = size;
  }
  draw(): string {
    return `chart ${this.#size} ${version}`;
  }
  close(): void {
    this.#size = 0;
  }
}

export default function shouted(text: string): string {
  return text.toUpperCase();
}
