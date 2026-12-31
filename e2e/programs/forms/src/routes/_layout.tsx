import type { JSX } from "rt:ui";

import { Leave } from "../islands.tsx";

export default function Root({ children }: { children: JSX.Element }): JSX.Element {
  return (
    <html lang="en">
      <head><meta charset="utf-8" /></head>
      <body><Leave />{children}<script type="module" src="/told"></script></body>
    </html>
  );
}
