+++
severity = "error"
summary = "A button or a link has no name."
help = "Write a text in it, or give it an `aria-label`."
+++

A screen reader says "button" and nothing else when the button has only an icon. The text of the `alt` of an image is a name too. What is hidden with `aria-hidden` is not.

```tsx wrong
// src/main.tsx
export const close = (
  <button type="button">
    <svg />
  </button>
);
```

```tsx right
// src/main.tsx
export const close = (
  <button type="button" aria-label="Close">
    <svg />
  </button>
);
```
