import type { JSX } from "rt:ui";

import { Called, Comments, Echo, Later, Photo } from "../islands.tsx";
import { known } from "../people.server.ts";

export const loader = (): string => known();

export default function Home({ data }: { data: string }): JSX.Element {
  return (
    <main>
      <h1>home</h1>
      <p id="known">{data}</p>
      <div id="called"><Called isCalled /></div>
      <div id="sent"><Called isCalled={false} /></div>
      <Comments />
      <Photo />
      <Echo />
      <Later />
    </main>
  );
}
