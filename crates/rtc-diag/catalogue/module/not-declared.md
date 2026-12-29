+++
severity = "error"
summary = "A package is imported that `rt.toml` does not list."
help = "Run `rt add` with its name, with `--crate` for a crate of Rust, or use the standard module the message suggests."
+++

Packages come from the rt registry, not from npm. Many popular npm packages have an equivalent in the standard library. The message names it.

```ts wrong
import express from "express";
export { express };
```

```ts right
import { server } from "./server";
export { server };
// src/server.ts
export const server = 1;
```
