+++
severity = "error"
summary = "A page of a folder `(.)name`, `(..)name` or `(...)name` can never intercept another one."
help = "Put the folder beside the `_layout.tsx` that shows the page, and write the page of the address too."
+++

The pages of a folder `(..)photo` take the place of those of `photo` when a link goes there from a page of the layout beside the
folder. `(.)` is for an address in the same level as the folder, each `(..)` goes a level up and `(...)` begins at
`src/routes/`. The levels are those of the address, so a group `(name)` and a slot `@name` are none.

A full load of the address shows its own page, which has to exist. The parameters in the address of the layout have to be at
the start of the one that it intercepts, because they say which layout is on the screen.

```tsx wrong
// src/routes/feed/_layout.tsx
import type { JSX } from "rt:ui";

export default function Feed(props: { children: JSX.Element; modal: JSX.Element }): JSX.Element {
  return <main>{props.children}{props.modal}</main>;
}
// src/routes/feed/@modal/(..)photo/[id].tsx
import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";

export default function Photo({ ctx }: { ctx: Ctx<{ id: string }> }): JSX.Element {
  return <dialog open>{ctx.params.id}</dialog>;
}
```

```tsx right
// src/routes/feed/_layout.tsx
import type { JSX } from "rt:ui";

export default function Feed(props: { children: JSX.Element; modal: JSX.Element }): JSX.Element {
  return <main>{props.children}{props.modal}</main>;
}
// src/routes/feed/index.tsx
import type { JSX } from "rt:ui";

export default function Home(): JSX.Element {
  return <h1>Photos</h1>;
}
// src/routes/feed/@modal/(..)photo/[id].tsx
import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";

export default function Photo({ ctx }: { ctx: Ctx<{ id: string }> }): JSX.Element {
  return <dialog open>{ctx.params.id}</dialog>;
}
// src/routes/photo/[id].tsx
import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";

export default function Photo({ ctx }: { ctx: Ctx<{ id: string }> }): JSX.Element {
  return <h1>{ctx.params.id}</h1>;
}
```
