import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";

import styles from "../styles/home.module.css";

export const prerender = true;

const WORDS = ["fiction", "poetry", "history", "travel", "science", "music", "art", "cooking"];

export default function Home(props: { ctx: Ctx }): JSX.Element {
  return (
    <main>
      <h1 class={styles.title}>Books</h1>
      <a href={props.ctx.url.href}>Home</a>
      <ul>{WORDS.map((word) => <li>Every book of {word} in the shop</li>)}</ul>
    </main>
  );
}
