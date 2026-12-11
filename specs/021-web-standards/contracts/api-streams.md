# Contract: Streams

The WHATWG Streams standard, backed by the engine's streams for sockets and files.

### `ReadableStream`

```ts
constructor(source?: UnderlyingSource<R>, strategy?: QueuingStrategy<R>);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.from`

```ts
static from<R>(iterable: Iterable<R> | AsyncIterable<R>): ReadableStream<R>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.locked`

```ts
readonly locked: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.cancel`

```ts
cancel(reason?: Error): Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.getReader`

```ts
getReader(options?: { mode?: "byob" }): ReadableStreamDefaultReader<R> | ReadableStreamBYOBReader;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.pipeThrough`

```ts
pipeThrough<T>(transform: ReadableWritablePair<T, R>, options?: StreamPipeOptions): ReadableStream<T>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.pipeTo`

```ts
pipeTo(dest: WritableStream<R>, options?: StreamPipeOptions): Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.tee`

```ts
tee(): [ReadableStream<R>, ReadableStream<R>];
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.values`

```ts
values(options?: { preventCancel?: boolean }): AsyncIterableIterator<R>;
```

Also `for await` over the stream.

### `ReadableStreamDefaultReader.prototype.read`

```ts
read(): Promise<ReadableStreamReadResult<R>>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamDefaultReader.prototype.releaseLock`

```ts
releaseLock(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamDefaultReader.prototype.cancel`

```ts
cancel(reason?: Error): Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamDefaultReader.prototype.closed`

```ts
readonly closed: Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamBYOBReader.prototype.read`

```ts
read<T extends ArrayBufferView>(view: T, options?: { min?: i64 }): Promise<ReadableStreamReadResult<T>>;
```

Reads from the socket directly into the given view.

### `ReadableStreamDefaultController.prototype.enqueue`

```ts
enqueue(chunk: R): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamDefaultController.prototype.close`

```ts
close(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamDefaultController.prototype.error`

```ts
error(e: Error): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamDefaultController.prototype.desiredSize`

```ts
readonly desiredSize: f64 | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStream`

```ts
constructor(sink?: UnderlyingSink<W>, strategy?: QueuingStrategy<W>);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStream.prototype.locked`

```ts
readonly locked: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStream.prototype.abort`

```ts
abort(reason?: Error): Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStream.prototype.close`

```ts
close(): Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStream.prototype.getWriter`

```ts
getWriter(): WritableStreamDefaultWriter<W>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStreamDefaultWriter.prototype.write`

```ts
write(chunk: W): Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStreamDefaultWriter.prototype.close`

```ts
close(): Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStreamDefaultWriter.prototype.abort`

```ts
abort(reason?: Error): Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStreamDefaultWriter.prototype.releaseLock`

```ts
releaseLock(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStreamDefaultWriter.prototype.ready`

```ts
readonly ready: Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStreamDefaultWriter.prototype.desiredSize`

```ts
readonly desiredSize: f64 | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TransformStream`

```ts
constructor(transformer?: Transformer<I, O>, writableStrategy?: QueuingStrategy<I>, readableStrategy?: QueuingStrategy<O>);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TransformStream.prototype.readable`

```ts
readonly readable: ReadableStream<O>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TransformStream.prototype.writable`

```ts
readonly writable: WritableStream<I>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ByteLengthQueuingStrategy`

```ts
constructor(init: { highWaterMark: f64 });
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CountQueuingStrategy`

```ts
constructor(init: { highWaterMark: f64 });
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CompressionStream`

```ts
constructor(format: "gzip" | "deflate" | "deflate-raw" | "brotli");
```

`brotli` is an rt extension, listed in `docs/js-divergences.md`.

### `DecompressionStream`

```ts
constructor(format: "gzip" | "deflate" | "deflate-raw" | "brotli");
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
