+++
severity = "error"
summary = "A page exports a function of Next.js that reads its data."
help = "Export `loader`, which takes `ctx` and returns the data; for a static page, export `prerender` and `paths` too."
+++

The `loader` of a page runs on the server before the page is rendered. The page takes what it returns in `props.data`. A page that exports `prerender` is rendered when the application is built. For a dynamic route, `paths` gives the parameters of each page.

```ts wrong
export async function getServerSideProps(): Promise<{ props: { name: string } }> {
  return { props: { name: "Ada" } };
}
```

```ts right
import type { Loader } from "rt:ui";
export const loader: Loader<{ id: string }, { name: string }> = (ctx) => ({ name: ctx.params.id });
```
