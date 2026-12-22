import { island, signal } from "rt:ui";

export const Counter = island(() => {
  const [count, setCount] = signal(0);
  return <button onClick={() => setCount(count() + 1)}>{count()}</button>;
});
