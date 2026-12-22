+++
severity = "warning"
summary = "A heading skips a level."
help = "Write the next level, and give the size with CSS."
+++

Many people move through a page from heading to heading. A level that is missing looks like a part they lost. Each JSX tree starts again, because the headings before it are in another component.

```tsx wrong
// src/main.tsx
export const page = (
  <main>
    <h1>Orders</h1>
    <h3>Today</h3>
  </main>
);
```

```tsx right
// src/main.tsx
export const page = (
  <main>
    <h1>Orders</h1>
    <h2>Today</h2>
  </main>
);
```
