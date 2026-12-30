// The islands as the server writes them (043 FR-001, FR-004, FR-006). The compiler gives `island` its last argument.
// @filename: main.ts
import { renderToString } from "rt:ui";
import { pages } from "./page.tsx";

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const page of pages()) {
    lines.push(await renderToString(page));
  }
  return lines.join("\n");
}
// @filename: page.tsx
import { For, island, type JSX, Match, Show, Suspense, Switch } from "rt:ui";

interface Counted {
  n: number;
  names: string[];
}

function Counter(props: Counted): JSX.Element {
  return (
    <p>
      n: {props.n}
      <Show when={props.n > 1} fallback="few">many</Show>
      <For each={props.names}>{(name) => <b>{name}</b>}</For>
      <Switch fallback="other"><Match when={props.n === 1}>one</Match></Switch>
      <Suspense fallback="wait">there</Suspense>
    </p>
  );
}

const Loaded = island(Counter, {}, "/_a/rt.js#/_a/a.js#Loaded");
const Seen = island(Counter, { load: "visible", name: "a\"b" }, "/_a/rt.js#/_a/a.js#Seen");
const Never = island(Counter, { load: "never" }, "/_a/rt.js#/_a/a.js#Never");
const Around = island(() => <div><Loaded n={1} names={[]} /></div>, { load: "idle" }, "/_a/rt.js#/_a/b.js#Around");

interface Data {
  low: number;
  none: number;
  long: i64;
  at: Date;
  bytes: Uint8Array;
  map: Map<string, number>;
  set: Set<number>;
  left?: string;
  text: string;
}

const Typed = island((props: Data) => props.text, {}, "/_a/rt.js#/_a/c.js#Typed");

export function pages(): JSX.Element[] {
  const data: Data = {
    low: -0,
    none: NaN,
    long: 9007199254740993,
    at: new Date(0),
    bytes: new Uint8Array([1, 2]),
    map: new Map([["a", 1]]),
    set: new Set([1, 2]),
    text: "<'\"&>",
  };
  return [
    <Loaded n={1} names={["x"]} />,
    <Seen n={2} names={[]} />,
    <Never n={3} names={["y"]} />,
    <Around />,
    <Typed {...data} />,
    <html><head><title>t</title></head><body><Loaded n={1} names={[]} /><Loaded n={2} names={[]} /><Seen n={1} names={[]} /></body></html>,
  ];
}
