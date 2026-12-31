import type { JSX } from "rt:ui";

import { Ceremonies } from "../ceremonies.tsx";

export default function Page(): JSX.Element {
  return (
    <html lang="en">
      <head><title>Passkeys</title></head>
      <body><Ceremonies person="ana" /></body>
    </html>
  );
}
