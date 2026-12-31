import { island, type JSX, signal } from "rt:ui";

/** A class that the compiler does not see, so its rules are only in the whole style sheet. */
const SEEN = ["se", "en"].join("");

/** An island that shows its heading after two clicks. */
function Counter(): JSX.Element {
  const [count, setCount] = signal(0);
  return (
    <section class={count() > 1 ? SEEN : ""}>
      <button type="button" onClick={() => setCount(count() + 1)}>Count</button>
      <p role="status">{count()} clicks</p>
      <h2>Counted</h2>
    </section>
  );
}

export const Clicks = island(Counter, { name: "clicks" });
