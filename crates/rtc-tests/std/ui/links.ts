// The addresses of a program without routes and its links (067 FR-005).
// @filename: main.ts
import { HashMap } from "rt:collections";
import { href, renderToString } from "rt:ui";
import { links } from "./page.tsx";

function refused(make: () => string): string {
  try {
    return make();
  } catch (error) {
    return error instanceof TypeError ? error.message : "another error";
  }
}

export async function run(): Promise<string> {
  const query = new HashMap<string, string | i64>();
  query.set("q", "a b&c");
  query.set("page", 2);
  const lines = [
    href("/", {}),
    href("/blog/:slug", { slug: "a post/ñ" }),
    href("/users/:id/orders", { id: 7 }, query),
    href("/docs/*path", { path: ["guides", "a b"] }),
    refused(() => href("/blog/:slug", {})),
    refused(() => href("/blog/:slug", { slug: "" })),
    refused(() => href("/a/:x/b", { x: ".." })),
    refused(() => href("/docs/*path", { path: [] })),
    refused(() => href("/docs/*path", { path: "a" })),
  ];
  for (const link of links()) {
    lines.push(await renderToString(link));
  }
  return lines.join("\n");
}
// @filename: page.tsx
import { href, type JSX, Link } from "rt:ui";

export function links(): JSX.Element[] {
  return [
    <Link href="/blog?x=1&y=2">All</Link>,
    <Link href={href("/blog/:slug", { slug: "a" })} class="post" prefetch="hover" replace scroll={false}>
      <b>One</b>
    </Link>,
    <Link href="/#top" prefetch="none" scroll aria-label="Up">Top</Link>,
  ];
}
