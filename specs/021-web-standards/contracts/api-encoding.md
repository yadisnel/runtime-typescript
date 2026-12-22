# Contract: Encoding

`TextEncoder`, `TextDecoder`, their streams, `atob` and `btoa`.

### `TextEncoder`

```ts
constructor();
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextEncoder.prototype.encode`

```ts
encode(input?: string): Uint8Array<ArrayBuffer>;
```

Copies the WTF-8 bytes, replacing lone surrogates (D-018).

### `TextEncoder.prototype.encodeInto`

```ts
encodeInto(source: string, destination: Uint8Array<ArrayBufferLike>): TextEncoderEncodeIntoResult;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextDecoder`

```ts
constructor(label?: string, options?: TextDecoderOptions);
```

Encodings: UTF-8, UTF-16LE, UTF-16BE, ISO-8859-1 to 16, windows-1250 to 1258 and the rest of the WHATWG Encoding standard.

### `TextDecoder.prototype.decode`

```ts
decode(input?: AllowSharedBufferSource, options?: TextDecodeOptions): string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextEncoderStream`

```ts
constructor();
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextEncoderStream.prototype.readable`

```ts
readonly readable: ReadableStream<Uint8Array<ArrayBuffer>>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextEncoderStream.prototype.writable`

```ts
readonly writable: WritableStream<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextDecoderStream`

```ts
constructor(label?: string, options?: TextDecoderOptions);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextDecoderStream.prototype.readable`

```ts
readonly readable: ReadableStream<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TextDecoderStream.prototype.writable`

```ts
readonly writable: WritableStream<BufferSource>;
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
