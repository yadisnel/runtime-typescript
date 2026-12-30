+++
severity = "error"
summary = "rt cannot read this call of `defineCollection`."
help = "Write the type of the data and the options in the call."
+++

rt reads the files of a collection when it builds your program, before any of your code runs. Write the folder and the
format as texts in the call itself and the type of the data between `<` and `>`. The folder has to be inside your project.

```ts wrong
import { defineCollection } from "rt:content";
interface Post {
  title: string;
}
const dir = "src/posts";
export const posts = defineCollection<Post>({ dir, format: "md" });
```

```ts right
import { defineCollection } from "rt:content";
interface Post {
  title: string;
}
export const posts = defineCollection<Post>({ dir: "src/posts", format: "md" });
```
