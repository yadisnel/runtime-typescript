+++
severity = "error"
summary = "An encryption uses the same nonce each time."
help = "Leave out `nonce`: `aead.encrypt` makes a random one and returns it."
+++

Two messages encrypted with the same key and the same nonce give away what they have in common. With AES-GCM they also let somebody forge messages. The nonce is no secret. Keep it beside the encrypted text.

```ts wrong
import { aead } from "rt:crypto";
export function hide(key: Uint8Array, text: string): Uint8Array {
  return aead.encrypt("aes-256-gcm", key, text, { nonce: new Uint8Array(12) }).ciphertext;
}
```

```ts right
import { aead } from "rt:crypto";
export function hide(key: Uint8Array, text: string): Uint8Array {
  return aead.encrypt("aes-256-gcm", key, text).ciphertext;
}
```
