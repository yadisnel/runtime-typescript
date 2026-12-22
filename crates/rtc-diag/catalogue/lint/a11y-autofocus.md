+++
severity = "warning"
summary = "An element takes the focus when the page opens."
help = "Remove `autoFocus`, or open the control in a `<dialog>`."
+++

A screen reader starts to read where the focus is, so what comes before is not heard. On a telephone the keyboard covers the page. The rule leaves out a control in a `<dialog>`, which the person has just asked for.

```tsx wrong
// src/main.tsx
export const search = <input aria-label="Search" autoFocus />;
```

```tsx right
// src/main.tsx
export const search = <input aria-label="Search" />;
```
