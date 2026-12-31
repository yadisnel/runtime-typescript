import { type JSX, Link, Title } from "rt:ui";

import { Where } from "../../where.tsx";

let count = 0;

export default function Photos(): JSX.Element {
  count += 1;
  return (
    <main>
      <Title>Feed</Title>
      <h1>feed</h1>
      <p id="count">{count}</p>
      <input id="field" aria-label="Note" />
      <Where of="feed" />
      <details id="more"><summary>More</summary>All of it</details>
      <div style="height: 4000px"></div>
      <Link id="to-one" href="/photo/1">one</Link> <Link id="to-two" href="/photo/2">two</Link>
      <div style="height: 4000px"></div>
    </main>
  );
}
