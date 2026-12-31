import type { JSX } from "rt:ui";

import { Count } from "./counter.tsx";

/** A page with an island, whose script uses it and tells the program what it shows. */
export function Counted(): JSX.Element {
  return (
    <html lang="en">
      <head><title>counted</title></head>
      <body><Count /><script src="/counted.js"></script></body>
    </html>
  );
}
