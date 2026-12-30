import { island, type JSX, Show, signal } from "rt:ui";

function Details(props: { text: string }): JSX.Element {
  const [isOpen, setOpen] = signal(false);
  return (
    <p>
      <button onClick={() => setOpen(!isOpen())}>More</button>
      <Show when={isOpen()}>{props.text}</Show>
    </p>
  );
}

export const More = island(Details);
