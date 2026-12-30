+++
severity = "error"
summary = "A folder `@name` of `src/routes/` gives no prop to a layout."
help = "Put the folder beside the `_layout.tsx` that declares a prop with its name, with `.tsx` pages and a `_default.tsx` for the other addresses."
+++

A folder `@team` is a slot of the `_layout.tsx` beside it, which gets the prop `team`. The name of the folder is not in the
address, so `dash/@team/members.tsx` is what `team` has in `/dash/members`. In the other addresses it is the
`_default.tsx` of the slot, or `null`.

The address needs a page too, which is `children`. The `_default.tsx` beside the layout is that page for the addresses that only
a slot has.

```tsx wrong
// src/routes/dash/@team/index.tsx
import type { JSX } from "rt:ui";

export default function Team(): JSX.Element {
  return <p>Ada and Grace</p>;
}
```

```tsx right
// src/routes/dash/_layout.tsx
import type { JSX } from "rt:ui";

export default function Dash(props: { children: JSX.Element; team: JSX.Element }): JSX.Element {
  return <main>{props.children}<aside>{props.team}</aside></main>;
}
// src/routes/dash/index.tsx
import type { JSX } from "rt:ui";

export default function Home(): JSX.Element {
  return <h1>Today</h1>;
}
// src/routes/dash/@team/index.tsx
import type { JSX } from "rt:ui";

export default function Team(): JSX.Element {
  return <p>Ada and Grace</p>;
}
```
