+++
severity = "error"
summary = "A JSX closing tag names another element than the one it closes."
help = "Close the elements in the reverse order of their opening."
+++

The names are compared with their capital letters. `<Card>` and `</card>` do not match.

```tsx wrong
// src/routes/index.tsx
export default () => <div>hello</span>;
```

```tsx right
// src/routes/index.tsx
export default () => <div>hello</div>;
```
