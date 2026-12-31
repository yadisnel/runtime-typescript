import { For, island, type JSX, Show, signal } from "rt:ui";

interface LikesProps {
  start: number;
  since: Date;
  names: string[];
}

/** What a click changes: its text, its rows and the part that `Show` chooses. */
function Counter(props: LikesProps): JSX.Element {
  const [count, setCount] = signal(props.start);
  const [names, setNames] = signal(props.names);
  const more = (): void => {
    setCount(count() + 1);
    setNames([`n${count()}`, ...names()]);
  };
  return (
    <section>
      <button disabled={count() > 2} onClick={more}>Likes: {count()}</button>
      <Show when={count() > 1} fallback="few">many</Show>
      <time>{props.since.getTime()}</time>
      <ul><For each={names()} key={(name) => name}>{(name) => <li>{name}</li>}</For></ul>
    </section>
  );
}

export const Likes = island(Counter);
export const Far = island(Counter, { load: "visible", name: "far" });
export const Idle = island(Counter, { load: "idle", name: "idle" });
export const Touched = island(Counter, { load: "interaction", name: "touched" });
export const Still = island(Counter, { load: "never" });
