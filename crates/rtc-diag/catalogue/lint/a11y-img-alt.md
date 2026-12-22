+++
severity = "error"
summary = "An image has no text for whoever does not see it."
help = "Write `alt` with what the image shows, or `alt=\"\"` if it only decorates."
+++

A screen reader says the `alt` of an image. Without one it says the name of the file, or nothing. The rule looks at `<img>`, `<area>` and the `Image` of `rt:ui`.

```tsx wrong
// src/main.tsx
export const page = <img src="/team.jpg" />;
```

```tsx right
// src/main.tsx
export const page = <img src="/team.jpg" alt="The team in the office" />;
```
