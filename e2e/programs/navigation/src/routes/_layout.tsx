import { type JSX, Link } from "rt:ui";

import { Moves, Where } from "../where.tsx";

export default function Root({ children }: { children: JSX.Element }): JSX.Element {
  return (
    <html lang="en">
      <head><meta charset="utf-8" /></head>
      <body>
        <nav id="menu">
          <Link id="to-home" href="/">home</Link> <Link id="to-red" href="/teams/red">red</Link>
          {" "}
          <Link id="to-blue" href="/teams/blue" prefetch="none">blue</Link>
          {" "}
          <Link id="to-query" href="/teams/red?page=2&tags=a&tags=b" prefetch="none">query</Link>
          {" "}
          <Link id="to-hash" href="/teams/red#end" prefetch="none">hash</Link>
          {" "}
          <Link id="to-feed" href="/feed" prefetch="none">feed</Link>
          {" "}
          <Link id="to-lost" href="/lost" prefetch="none">lost</Link>
          {" "}
          <Link id="to-moving" href="/moving" prefetch="none">moving</Link>
          {" "}
          <Link id="to-home-moving" href="/" prefetch="none" viewTransition>home</Link>
          {" "}
          <Link id="to-photo" href="/photo/9" prefetch="hover">photo</Link>
        </nav>
        <Where of="root" />
        <Moves />
        {children}
        <script type="module" src="/told"></script>
      </body>
    </html>
  );
}
