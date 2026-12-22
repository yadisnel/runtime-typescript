+++
severity = "error"
summary = "An element of a component of React has an event handler."
help = "Put the component inside `island`, which sends its code to the browser."
+++

A component of rt is rendered on the server and sends no code to the browser, so nothing would call the handler. `island` marks the components that run in the browser too.

```ts wrong
export * from "./save";
// src/save.tsx
import React from "react";
export const Save = () => <button onClick={() => console.log("saved")}>Save</button>;
```

```ts right
export * from "./save";
// src/save.tsx
import { island } from "rt:ui";
export const Save = island(() => <button onClick={() => console.log("saved")}>Save</button>);
```
