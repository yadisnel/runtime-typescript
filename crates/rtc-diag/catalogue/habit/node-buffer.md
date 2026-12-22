+++
severity = "error"
summary = "`Buffer` of Node is used."
help = "Use `Bytes` of `rt:bytes`: `Bytes.from(text)`, `toHex()`, `toBase64()`, `toText()`."
+++

`Bytes` holds bytes that do not change. Each encoding is a method of its own. A `Uint8Array` works as in the browser.

```ts wrong
export const hex: string = Buffer.from("hello").toString("hex");
```

```ts right
import { Bytes } from "rt:bytes";
export const hex: string = Bytes.from("hello").toHex();
```
