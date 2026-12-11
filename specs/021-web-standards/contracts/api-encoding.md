# Contract: Encoding

`TextEncoder`, `TextDecoder`, their streams, `atob` and `btoa`.

### `TextEncoder`

```ts
constructor();
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextEncoder.prototype.encode`

```ts
encode(input?: string): Uint8Array;
```

Copies the WTF-8 bytes, replacing lone surrogates (D-018).

### `TextEncoder.prototype.encodeInto`

```ts
encodeInto(src: string, dest: Uint8Array): { read: i64; written: i64 };
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextDecoder`

```ts
constructor(label?: string, options?: { fatal?: boolean; ignoreBOM?: boolean });
```

Encodings: UTF-8, UTF-16LE, UTF-16BE, ISO-8859-1 to 16, windows-1250 to 1258 and the rest of the WHATWG Encoding standard.

### `TextDecoder.prototype.decode`

```ts
decode(input?: BufferSource, options?: { stream?: boolean }): string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextEncoderStream`

```ts
constructor();
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextDecoderStream`

```ts
constructor(label?: string, options?: { fatal?: boolean; ignoreBOM?: boolean });
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `atob`

```ts
function atob(data: string): string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `btoa`

```ts
function btoa(data: string): string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
