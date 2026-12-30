+++
severity = "error"
summary = "A page, a layout or an error page of `src/routes/` is not one."
help = "Export the component by default, and give its props the types that the page gets: `data`, what its `loader` gives, and `ctx`."
+++

The default export of a `.tsx` file of `src/routes/` is a component. The function `loader` of the same file gives its prop
`data`, and the context of the request comes in `ctx`. The component of a `_layout.tsx` gets `children` and `ctx`. The one of an
`_error.tsx` also knows the `error` and its `status`. A page already answers the `GET` of its address, so it exports no
function with that name.

```tsx wrong
// src/routes/index.tsx
import type { JSX } from "rt:ui";

export function Home(): JSX.Element {
  return <h1>Hello</h1>;
}
```

```tsx right
// src/routes/index.tsx
import type { JSX } from "rt:ui";

export default function Home(): JSX.Element {
  return <h1>Hello</h1>;
}
```
