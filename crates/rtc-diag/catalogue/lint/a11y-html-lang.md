+++
severity = "error"
summary = "The page does not say its language."
help = "Write `lang` in `<html>`, such as `lang=\"en\"`."
+++

A screen reader picks its voice by the `lang` of the page. Without it a text in Spanish is read with the sounds of another language. The browser also needs it to divide words at the end of a line.

```tsx wrong
// src/main.tsx
export const layout = (
  <html>
    <body />
  </html>
);
```

```tsx right
// src/main.tsx
export const layout = (
  <html lang="en">
    <body />
  </html>
);
```
