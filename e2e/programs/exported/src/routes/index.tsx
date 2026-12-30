import type { JSX } from "rt:ui";

import { More } from "../more.tsx";
import styles from "../styles/home.module.css";

export default function Home(): JSX.Element {
  return (
    <main>
      <h1 class={styles.title}>The manual</h1>
      <a href="/posts/first">The first post</a>
      <More text="It has two posts" />
    </main>
  );
}
