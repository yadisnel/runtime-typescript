+++
severity = "error"
summary = "The file is not an image that rt reads."
help = "Export the image again as PNG, JPEG, WebP, GIF, AVIF or SVG."
+++

rt reads each image that a module imports. `Image` needs its size and smaller files made from it. A file that ends too
soon or has another format cannot be in a page, even when its name is the one of an image.

```ts wrong
import logo from "./logo.svg";
export const width = logo.width;
// src/logo.svg
<svg viewBox="0 0 10 10"><g></svg>
```

```ts right
import logo from "./logo.svg";
export const width = logo.width;
// src/logo.svg
<svg viewBox="0 0 10 10"><g></g></svg>
```
