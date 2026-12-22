+++
severity = "error"
summary = "A JSX element is not a component, or its props do not fit."
help = "Use a function that returns JSX, with the props it declares."
+++

The tag of a component starts with a capital letter and names a function whose parameter is the object of its props.

```tsx wrong
import { page } from "./page";
export { page };
// src/page.tsx
declare namespace JSX {
  interface Element {
    html: string;
  }
}
const Title = 1;
export const page = <Title />;
```

```tsx right
import { page } from "./page";
export { page };
// src/page.tsx
declare namespace JSX {
  interface Element {
    html: string;
  }
}
function Title(): JSX.Element {
  return { html: "<h1>Home</h1>" };
}
export const page = <Title />;
```
