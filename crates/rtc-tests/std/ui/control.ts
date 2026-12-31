// The components that choose, repeat, give a value and handle an error.
// @filename: main.ts
import { renderToString } from "rt:ui";
import { pages } from "./page.tsx";

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const page of pages()) {
    try {
      lines.push(await renderToString(page));
    } catch (error) {
      lines.push(error instanceof Error ? `${error.code ?? error.name}: ${error.message}` : "?");
    }
  }
  return lines.join("\n");
}
// @filename: page.tsx
import {
  batch,
  type Component,
  computed,
  createContext,
  Dynamic,
  effect,
  ErrorBoundary,
  For,
  type JSX,
  Match,
  onCleanup,
  onMount,
  Portal,
  Show,
  signal,
  store,
  Suspense,
  Switch,
  untrack,
  useContext,
} from "rt:ui";

const Theme = createContext("light");

function Shown(): JSX.Element {
  return <i>{useContext(Theme)}</i>;
}

function Broken(props: { why: string }): JSX.Element {
  throw new Error(props.why);
}

async function BrokenLater(): Promise<JSX.Element> {
  await Promise.resolve();
  throw new Error("later");
}

async function AskedLate(): Promise<JSX.Element> {
  await Promise.resolve();
  return useContext(Theme);
}

function Counter(): JSX.Element {
  const [count, setCount] = signal(1);
  setCount(5);
  setCount((previous) => previous + 1);
  const [state, change] = store({ user: { name: "ana" }, tags: ["a"] });
  change((all) => {
    all.user.name = "eva";
    all.tags.push("b");
  });
  return <b>{count()}{state.user.name}{state.tags}</b>;
}

function Derived(): JSX.Element {
  const [count, setCount] = signal(2, { equals: (a, b) => a === b });
  const double = computed(() => count() * 2);
  const never = (): void => setCount(100);
  effect(never);
  onMount(never);
  onCleanup(never);
  const last = batch(() => {
    setCount(3);
    setCount(4);
    return "batch";
  });
  return <b>{double()} {untrack(count)} {last}</b>;
}

function Named(props: { name: string }): JSX.Element {
  return <i>{props.name}</i>;
}

function Loud(props: { name: string }): JSX.Element {
  return <b>{props.name}!</b>;
}

function choice(kind: number): JSX.Element {
  return (
    <Switch fallback="none">
      <Match when={kind === 1}>one</Match>
      <Match when={kind > 0}>
        <Switch><Match when={kind}>inner {kind}</Match></Switch>
      </Match>
    </Switch>
  );
}

export function pages(): JSX.Element[] {
  const name: string | null = "ana";
  const components: Component<{ name: string }>[] = [Named, Loud];
  return [
    <Show when={name} fallback="no">{(given) => <b>{given.toUpperCase()}</b>}</Show>,
    <Show when={false} fallback={<i>no</i>}>yes</Show>,
    <For each={["a", "b"]}>{(value, index) => <li>{index()}{value}</li>}</For>,
    <For each={[] as string[]} fallback="empty">{(value) => value}</For>,
    choice(1),
    choice(2),
    choice(0),
    <><Shown /><Theme.Provider value="dark"><Shown /><p><Shown /></p></Theme.Provider><Shown /></>,
    <ErrorBoundary fallback={(error) => <u>{error.message}</u>}>before<Broken why="now" /></ErrorBoundary>,
    <ErrorBoundary fallback={(error) => <u>{error.message}</u>}>before<BrokenLater /></ErrorBoundary>,
    <Broken why="nobody" />,
    <AskedLate />,
    <div><Portal>x</Portal><Counter /></div>,
    <Suspense fallback="wait"><Shown /></Suspense>,
    <Derived />,
    <>{components.map((component) => <Dynamic component={component} name="ana" />)}</>,
    <><Match when={1}>alone</Match><Match when={0}>never</Match><Match when="b">again</Match></>,
  ];
}
