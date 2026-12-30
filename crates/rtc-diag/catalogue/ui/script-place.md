+++
severity = "error"
summary = "A `Script` with the strategy `beforeInteractive` is not in the first layout."
help = "Move the `Script` to `src/routes/_layout.tsx`, or give it another strategy."
+++

A script with the strategy `beforeInteractive` goes in the head of the document and runs before any other. The first layout is
the only part of a page that is always there when the browser begins to read it. The rest may come later, after other scripts
have run. The first layout is `src/routes/_layout.tsx`, or the one of a group or of the folder of a host.

```tsx wrong
// src/routes/index.tsx
import { type JSX, Script } from "rt:ui";

export default function Home(): JSX.Element {
  return <Script src="https://cdn.example.com/consent.js" strategy="beforeInteractive" />;
}
```

```tsx right
// src/routes/index.tsx
import { type JSX, Script } from "rt:ui";

export default function Home(): JSX.Element {
  return <Script src="https://cdn.example.com/chat.js" strategy="lazyOnload" />;
}
```
