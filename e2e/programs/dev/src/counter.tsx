import { island, type JSX, signal } from "rt:ui";

function Counter(): JSX.Element {
  const [count, setCount] = signal(0);
  return (
    <p>
      <button onClick={() => setCount(count() + 1)}>{count()}</button>
      <input name="note" aria-label="Note" />
    </p>
  );
}

export const Count = island(Counter, { load: "load" });
