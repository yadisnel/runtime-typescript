+++
severity = "error"
summary = "The style sheet imports one of another site."
help = "Copy the sheet into the project and import it by its path."
+++

The program serves all that its pages need, so a page does not wait for another site and that site does not know who reads it. An `@import` takes a sheet of the project.

```ts wrong
import "./global.css";
// src/global.css
@import "https://fonts.example.com/inter.css";
```

```ts right
import "./global.css";
// src/global.css
@import "./inter.css";
// src/inter.css
body { font-family: Inter; }
```
