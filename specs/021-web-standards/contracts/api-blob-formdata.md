# Contract: `Blob`, `File` and `FormData`

Binary objects and form data.

### `Blob`

```ts
constructor(parts?: BlobPart[], options?: { type?: string });
```

Bytes held in memory; created from a request body without copying.

### `Blob.prototype.size`

```ts
readonly size: i64;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Blob.prototype.type`

```ts
readonly type: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Blob.prototype.slice`

```ts
slice(start?: i64, end?: i64, type?: string): Blob;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Blob.prototype.arrayBuffer`

```ts
arrayBuffer(): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Blob.prototype.bytes`

```ts
bytes(): Promise<Uint8Array>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Blob.prototype.text`

```ts
text(): Promise<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Blob.prototype.stream`

```ts
stream(): ReadableStream<Uint8Array>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `File`

```ts
constructor(parts: BlobPart[], name: string, options?: { type?: string; lastModified?: f64 });
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `File.prototype.name`

```ts
readonly name: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `File.prototype.lastModified`

```ts
readonly lastModified: f64;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData`

```ts
constructor();
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.append`

```ts
append(name: string, value: string | Blob, filename?: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.delete`

```ts
delete(name: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.get`

```ts
get(name: string): FormDataEntryValue | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.getAll`

```ts
getAll(name: string): FormDataEntryValue[];
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.has`

```ts
has(name: string): boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.set`

```ts
set(name: string, value: string | Blob, filename?: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.entries`

```ts
entries(): FormDataIterator<[string, FormDataEntryValue]>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.keys`

```ts
keys(): FormDataIterator<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.values`

```ts
values(): FormDataIterator<FormDataEntryValue>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `FormData.prototype.forEach`

```ts
forEach(f: (value: FormDataEntryValue, name: string) => void): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
