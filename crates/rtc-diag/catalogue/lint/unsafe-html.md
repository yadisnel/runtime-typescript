+++
severity = "error"
summary = "`unsafeHTML` gets a text that is not constant."
help = "Give the text as a child of an element, which escapes it, or a literal."
+++

`unsafeHTML` puts a text in the page as it is. If a part of that text comes from a person, that person can run code in the browser of everybody who opens the page. The rule accepts a literal, a `const` that holds one and what `comptime` gives, because those texts are yours.

```ts wrong
import { unsafeHTML } from "rt:ui";
export const show = (name: string): string => unsafeHTML(`<b>${name}</b>`);
```

```ts right
import { unsafeHTML } from "rt:ui";
export const line = unsafeHTML("<hr>");
```
