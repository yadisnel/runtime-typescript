+++
severity = "error"
summary = "An element that is not a control has `onClick`."
help = "Use a `<button>`, or give the element a role, a `tabIndex` and a key handler."
+++

The keyboard does not reach a `<div>`, and pressing Enter on it does nothing. A `<button>` has both without more code.

```tsx wrong
// src/main.tsx
export const card = <div onClick={() => open()}>Open</div>;
function open(): void {}
```

```tsx right
// src/main.tsx
export const card = (
  <button type="button" onClick={() => open()}>
    Open
  </button>
);
function open(): void {}
```
