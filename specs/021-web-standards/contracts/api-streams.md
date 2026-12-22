# Contract: Streams

The WHATWG Streams standard, backed by the engine's streams for sockets and files.

### `ReadableStream`

```ts
new (underlyingSource: UnderlyingByteSource, strategy?: { highWaterMark?: number }): ReadableStream<Uint8Array<ArrayBuffer>>;
new <R = any>(underlyingSource: UnderlyingDefaultSource<R>, strategy?: QueuingStrategy<R>): ReadableStream<R>;
new <R = any>(underlyingSource?: UnderlyingSource<R>, strategy?: QueuingStrategy<R>): ReadableStream<R>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.from`

```ts
static from<R>(iterable: Iterable<R> | AsyncIterable<R>): ReadableStream<R>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests. The library of TypeScript 7.0.2
does not declare it, so the official compiler reports its use (D-072).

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
getReader(options: { mode: "byob" }): ReadableStreamBYOBReader;
getReader(): ReadableStreamDefaultReader<R>;
getReader(options?: ReadableStreamGetReaderOptions): ReadableStreamReader<R>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.pipeThrough`

```ts
pipeThrough<T>(transform: ReadableWritablePair<T, R>, options?: StreamPipeOptions): ReadableStream<T>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.pipeTo`

```ts
pipeTo(destination: WritableStream<R>, options?: StreamPipeOptions): Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.tee`

```ts
tee(): [ReadableStream<R>, ReadableStream<R>];
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStream.prototype.values`

```ts
values(options?: ReadableStreamIteratorOptions): ReadableStreamAsyncIterator<R>;
```

Also `for await` over the stream.

### `ReadableStream.prototype.[Symbol.asyncIterator]`

```ts
[Symbol.asyncIterator](options?: ReadableStreamIteratorOptions): ReadableStreamAsyncIterator<R>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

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
read<T extends Exclude<BufferSource, ArrayBuffer>>(view: T, options?: ReadableStreamBYOBReaderReadOptions): Promise<ReadableStreamReadResult<T>>;
```

Reads from the socket directly into the given view.

### `ReadableStreamBYOBReader.prototype.releaseLock`

```ts
releaseLock(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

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
error(e?: Error): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamDefaultController.prototype.desiredSize`

```ts
readonly desiredSize: f64 | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStream`

```ts
new <W = any>(underlyingSink?: UnderlyingSink<W>, strategy?: QueuingStrategy<W>): WritableStream<W>;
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

### `WritableStreamDefaultWriter.prototype.closed`

```ts
readonly closed: Promise<void>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TransformStream`

```ts
new <I = any, O = any>(transformer?: Transformer<I, O>, writableStrategy?: QueuingStrategy<I>, readableStrategy?: QueuingStrategy<O>): TransformStream<I, O>;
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
constructor(init: QueuingStrategyInit);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ByteLengthQueuingStrategy.prototype.highWaterMark`

```ts
readonly highWaterMark: number;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ByteLengthQueuingStrategy.prototype.size`

```ts
readonly size: QueuingStrategySize<ArrayBufferView>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CountQueuingStrategy`

```ts
constructor(init: QueuingStrategyInit);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CountQueuingStrategy.prototype.highWaterMark`

```ts
readonly highWaterMark: number;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CountQueuingStrategy.prototype.size`

```ts
readonly size: QueuingStrategySize;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CompressionStream`

```ts
constructor(format: CompressionFormat);
```

`brotli` is an rt extension, listed in `docs/js-divergences.md`.

### `CompressionStream.prototype.readable`

```ts
readonly readable: ReadableStream<Uint8Array<ArrayBuffer>>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CompressionStream.prototype.writable`

```ts
readonly writable: WritableStream<BufferSource>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `DecompressionStream`

```ts
constructor(format: CompressionFormat);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `DecompressionStream.prototype.readable`

```ts
readonly readable: ReadableStream<Uint8Array<ArrayBuffer>>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `DecompressionStream.prototype.writable`

```ts
readonly writable: WritableStream<BufferSource>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableByteStreamController.prototype.byobRequest`

```ts
readonly byobRequest: ReadableStreamBYOBRequest | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableByteStreamController.prototype.desiredSize`

```ts
readonly desiredSize: number | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableByteStreamController.prototype.close`

```ts
close(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableByteStreamController.prototype.enqueue`

```ts
enqueue(chunk: ArrayBufferView<ArrayBuffer>): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableByteStreamController.prototype.error`

```ts
error(e?: Error): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamBYOBRequest.prototype.view`

```ts
readonly view: ArrayBufferView<ArrayBuffer> | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamBYOBRequest.prototype.respond`

```ts
respond(bytesWritten: number): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `ReadableStreamBYOBRequest.prototype.respondWithNewView`

```ts
respondWithNewView(view: ArrayBufferView<ArrayBuffer>): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStreamDefaultController.prototype.signal`

```ts
readonly signal: AbortSignal;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `WritableStreamDefaultController.prototype.error`

```ts
error(e?: Error): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TransformStreamDefaultController.prototype.desiredSize`

```ts
readonly desiredSize: number | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TransformStreamDefaultController.prototype.enqueue`

```ts
enqueue(chunk?: O): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TransformStreamDefaultController.prototype.error`

```ts
error(reason?: Error): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `TransformStreamDefaultController.prototype.terminate`

```ts
terminate(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
