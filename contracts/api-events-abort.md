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
static timeout(milliseconds: number): AbortSignal;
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
onabort: ((this: AbortSignal, ev: Event) => any) | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortSignal.prototype.addEventListener`

```ts
addEventListener<K extends keyof AbortSignalEventMap>(type: K, listener: (this: AbortSignal, ev: AbortSignalEventMap[K]) => any, options?: boolean | AddEventListenerOptions): void;
addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `AbortSignal.prototype.removeEventListener`

```ts
removeEventListener<K extends keyof AbortSignalEventMap>(type: K, listener: (this: AbortSignal, ev: AbortSignalEventMap[K]) => any, options?: boolean | EventListenerOptions): void;
removeEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | EventListenerOptions): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event`

```ts
constructor(type: string, eventInitDict?: EventInit);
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

### `Event.prototype.bubbles`

```ts
readonly bubbles: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.cancelable`

```ts
readonly cancelable: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.composed`

```ts
readonly composed: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.currentTarget`

```ts
readonly currentTarget: EventTarget | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.defaultPrevented`

```ts
readonly defaultPrevented: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.isTrusted`

```ts
readonly isTrusted: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.target`

```ts
readonly target: EventTarget | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.timeStamp`

```ts
readonly timeStamp: DOMHighResTimeStamp;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.composedPath`

```ts
composedPath(): EventTarget[];
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Event.prototype.stopPropagation`

```ts
stopPropagation(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CustomEvent`

```ts
new <T>(type: string, eventInitDict?: CustomEventInit<T>): CustomEvent<T>;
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
addEventListener(type: string, callback: EventListenerOrEventListenerObject | null, options?: AddEventListenerOptions | boolean): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `EventTarget.prototype.removeEventListener`

```ts
removeEventListener(type: string, callback: EventListenerOrEventListenerObject | null, options?: EventListenerOptions | boolean): void;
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

A subclass of `Error`. Its `name` says which exception it is.

### `DOMException.prototype.code`

```ts
readonly code: string;
```

`ERR_DOM_EXCEPTION`, since every error of the standard library has a text there (JD-120).

### `DOMException.prototype.message`

```ts
readonly message: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `DOMException.prototype.name`

```ts
readonly name: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
