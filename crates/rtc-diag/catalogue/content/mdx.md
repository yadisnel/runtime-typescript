+++
severity = "error"
summary = "The code of a text of MDX is not right."
help = "Correct the tag, the expression or the import at that line."
+++

A text of MDX is Markdown with elements and with code between braces. It can import and export as a module does. Each tag
that opens an element needs the one that closes it. To write a brace or a `<` as text, put a backslash before it.

```ts wrong
import { defineCollection } from "rt:content";
interface Post {
  title: string;
}
export const posts = defineCollection<Post>({ dir: "src/posts", format: "mdx" });
// src/posts/one.mdx
---
title: One
---
<em>The text.
```

```ts right
import { defineCollection } from "rt:content";
interface Post {
  title: string;
}
export const posts = defineCollection<Post>({ dir: "src/posts", format: "mdx" });
// src/posts/one.mdx
---
title: One
---
<em>The text.</em>
```
