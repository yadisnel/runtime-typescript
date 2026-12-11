# Contract: Events and abort signals

DOM events reduced to `EventTarget`, `Event`, `CustomEvent`; abort signals.

### `AbortController`

```ts
constructor();
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortController.prototype.signal`

```ts
readonly signal: AbortSignal;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortController.prototype.abort`

```ts
abort(reason?: Error): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortSignal.abort`

```ts
static abort(reason?: Error): AbortSignal;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortSignal.timeout`

```ts
static timeout(ms: f64): AbortSignal;
```

A timer on the current core.

### `AbortSignal.any`

```ts
static any(signals: AbortSignal[]): AbortSignal;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortSignal.prototype.aborted`

```ts
readonly aborted: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortSignal.prototype.reason`

```ts
readonly reason: Error | undefined;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortSignal.prototype.throwIfAborted`

```ts
throwIfAborted(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortSignal.prototype.onabort`

```ts
onabort: ((e: Event) => void) | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event`

```ts
constructor(type: string, init?: EventInit);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.type`

```ts
readonly type: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.preventDefault`

```ts
preventDefault(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.stopImmediatePropagation`

```ts
stopImmediatePropagation(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CustomEvent`

```ts
constructor(type: string, init?: CustomEventInit<T>);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CustomEvent.prototype.detail`

```ts
readonly detail: T;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `EventTarget`

```ts
constructor();
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `EventTarget.prototype.addEventListener`

```ts
addEventListener(type: string, listener: (e: Event) => void, options?: AddEventListenerOptions | boolean): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `EventTarget.prototype.removeEventListener`

```ts
removeEventListener(type: string, listener: (e: Event) => void, options?: EventListenerOptions | boolean): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `EventTarget.prototype.dispatchEvent`

```ts
dispatchEvent(event: Event): boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `DOMException`

```ts
constructor(message?: string, name?: string);
```

A subclass of `Error` with `name` and the legacy `code`.
