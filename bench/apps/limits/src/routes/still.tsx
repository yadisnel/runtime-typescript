import type { JSX } from "rt:ui";

export const prerender = true;

export default function Still(): JSX.Element {
  return (<main><h1>A page that never changes</h1><p>The server has it in memory.</p></main>);
}
