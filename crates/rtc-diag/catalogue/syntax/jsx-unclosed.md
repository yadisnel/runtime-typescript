+++
severity = "error"
summary = "A JSX element is opened and never closed."
help = "Add the closing tag, or end the tag with `/>` when it has nothing inside."
+++

Every element has a closing tag, also those that HTML lets you leave open, such as `<br />`.

```tsx wrong
// src/routes/index.tsx
export default () => <main>hello;
```

```tsx right
// src/routes/index.tsx
export default () => <main>hello</main>;
```
