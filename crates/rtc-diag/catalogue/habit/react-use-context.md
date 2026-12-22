+++
severity = "error"
summary = "`useContext` of React is called."
help = "Import `createContext` and `useContext` from `rt:ui`."
+++

The contexts of `rt:ui` are made and read with functions of the same names. The context has to come from `rt:ui` too.

```ts wrong
import { createContext, useContext } from "react";
const Theme = createContext("light");
export const theme = () => useContext(Theme);
```

```ts right
import { createContext, useContext } from "rt:ui";
const Theme = createContext("light");
export const theme = (): string => useContext(Theme);
```
