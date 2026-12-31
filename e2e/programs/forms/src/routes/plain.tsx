import type { JSX } from "rt:ui";

import { Called } from "../islands.tsx";
import { known } from "../people.server.ts";

export const loader = (): string => known();

/** The page that a browser without JavaScript has. */
export default function Plain({ data }: { data: string }): JSX.Element {
  return (<main><h1>plain</h1><p id="known">{data}</p><Called isCalled={false} /></main>);
}
