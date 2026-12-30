+++
severity = "error"
summary = "The data of a file of content is not right."
help = "Correct the head of the file, between its two lines `---`."
+++

rt reads the files of a collection when it builds your program. The head of each one is YAML, and it has the fields of the
type that `defineCollection` names. A head that is not YAML, or whose fields are not those, stops the build with the path of
the file and the problem. The files of JSON and YAML are data as a whole.

```ts wrong
import { defineCollection } from "rt:content";
interface Post {
  title: string;
}
export const posts = defineCollection<Post>({ dir: "src/posts", format: "md" });
// src/posts/one.md
---
title: [One
---
The text.
```

```ts right
import { defineCollection } from "rt:content";
interface Post {
  title: string;
}
export const posts = defineCollection<Post>({ dir: "src/posts", format: "md" });
// src/posts/one.md
---
title: One
---
The text.
```
