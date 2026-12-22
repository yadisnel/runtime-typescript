+++
severity = "error"
summary = "A role or an `aria-*` attribute does not exist, or its element does not take it."
help = "Use a role and attributes of WAI-ARIA 1.2 that the element takes."
+++

A browser says nothing about a wrong name or a wrong value. Whoever uses a screen reader does not hear it. The rule has the tables of WAI-ARIA 1.2 and of ARIA in HTML.

```tsx wrong
// src/main.tsx
export const menu = (
  <button type="button" aria-expandd="false">
    Menu
  </button>
);
```

```tsx right
// src/main.tsx
export const menu = (
  <button type="button" aria-expanded="false">
    Menu
  </button>
);
```
