import type { Ctx } from "rt:http";
import { island, type JSX, signal } from "rt:ui";

import styles from "../styles/book.module.css";

function Counter({ start }: { start: number }): JSX.Element {
  const [count, setCount] = signal(start);
  return <button type="button" class={styles.title} onClick={() => setCount(count() + 1)}>
    {count()}
  </button>;
}

export const Copies = island(Counter);

export async function loader(_: Ctx): Promise<number> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 500);
  });
  return 7;
}

export default function Early({ data }: { data: number }): JSX.Element {
  return <main><Copies start={data} /></main>;
}
