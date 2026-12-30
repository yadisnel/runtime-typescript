+++
severity = "error"
summary = "A link goes to an address that no route of the program has."
help = "Correct the address, or add the file of the route. With parameters, write it with `href(pattern, params)`; for another site or a file of `assets/`, use `<a>`."
+++

`Link` and `href` know the routes of `src/routes/`, so a misspelled address does not compile. An address may have a query
or a fragment behind the path. A text whose value is not known until the program runs is refused too: `href` makes the
address of a route from its pattern and its parameters, each one encoded.

```tsx wrong
// src/routes/index.tsx
import { type JSX, Link } from "rt:ui";

export default function Home(): JSX.Element {
  return <Link href="/blgo">Blog</Link>;
}
// src/routes/blog/index.tsx
import type { JSX } from "rt:ui";

export default function Blog(): JSX.Element {
  return <h1>Blog</h1>;
}
```

```tsx right
// src/routes/index.tsx
import { href, type JSX, Link } from "rt:ui";

export default function Home(): JSX.Element {
  return (
    <nav>
      <Link href="/blog">Blog</Link>
      <Link href={href("/blog/:slug", { slug: "first" })}>The first post</Link>
    </nav>
  );
}
// src/routes/blog/index.tsx
import type { JSX } from "rt:ui";

export default function Blog(): JSX.Element {
  return <h1>Blog</h1>;
}
// src/routes/blog/[slug].tsx
import type { JSX } from "rt:ui";

export default function Post(): JSX.Element {
  return <h1>A post</h1>;
}
```
