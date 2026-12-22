+++
severity = "error"
summary = "`next/link` is imported."
help = "Import `Link` from `rt:ui`: `import { Link } from \"rt:ui\"`."
+++

`Link` of `rt:ui` changes the page without loading it again and prefetches it, as the one of Next.js does. It is a named export. `rt` checks its `href` against the routes of the application.

```ts wrong
export * from "./home";
// src/home.tsx
import Link from "next/link";
export const Home = () => <Link href="/">Home</Link>;
```

```ts right
export * from "./home";
// src/home.tsx
import { Link } from "rt:ui";
export const Home = () => <Link href="/">Home</Link>;
```
