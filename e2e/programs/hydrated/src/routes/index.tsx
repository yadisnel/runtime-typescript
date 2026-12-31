import type { JSX } from "rt:ui";

import { Clicks } from "../counter.tsx";
import terms from "../terms.txt";

export default function Page(): JSX.Element {
  return (<main><h1>Counter</h1><a href={terms.url}>Terms</a><Clicks /></main>);
}
