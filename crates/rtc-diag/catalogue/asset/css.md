+++
severity = "error"
summary = "The style sheet is not right."
help = "Correct the sheet at the place of the message."
+++

A browser leaves out what it does not understand in a style sheet without a message. rt reads the sheets that your
modules import when it checks them. A wrong one stops the build with a message at its place.

```ts wrong
import styles from "./card.module.css";
export const card = styles.card;
// src/card.module.css
.card { color red; }
```

```ts right
import styles from "./card.module.css";
export const card = styles.card;
// src/card.module.css
.card { color: red; }
```
