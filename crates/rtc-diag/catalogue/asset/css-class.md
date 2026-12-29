+++
severity = "error"
summary = "The CSS module has no class with this name."
help = "Write a class of the sheet, or add this one to it."
+++

The import of a file that ends in `.module.css` has a property for each class of the sheet. The value is the name that the class has in the pages, which no other sheet has.

```ts wrong
import styles from "./card.module.css";
export const title = styles.titel;
// src/card.module.css
.title { color: red; }
```

```ts right
import styles from "./card.module.css";
export const title = styles.title;
// src/card.module.css
.title { color: red; }
```
