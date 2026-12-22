+++
severity = "error"
summary = "A form control has no label."
help = "Put it inside a `<label>`, or give it an `aria-label`."
+++

Whoever does not see the page hears the label of a control when it takes the focus. A `placeholder` goes away with the first letter. A label may be around the control, or name its `id` with `for`. A component around the control may have the label, so the rule says nothing there.

```tsx wrong
// src/main.tsx
export const form = <input name="email" placeholder="Email" />;
```

```tsx right
// src/main.tsx
export const form = (
  <label>
    Email <input name="email" />
  </label>
);
```
