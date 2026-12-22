+++
severity = "error"
summary = "A `tabIndex` over 0 changes the order of the keyboard."
help = "Write `tabIndex={0}`, and put the element where it goes in the page."
+++

An element with a positive `tabIndex` goes before every element without one, wherever it is. With 0 it goes in the order of the page. With -1 only your code gives it the focus.

```tsx wrong
// src/main.tsx
export const box = <div tabIndex={3} />;
```

```tsx right
// src/main.tsx
export const box = <div tabIndex={0} />;
```
