# Contract: `rt:cache`

Exports of `rt:cache`.

### `LruCache`

```ts
constructor(options: { maxEntries?: i64; maxBytes?: i64; ttl?: Duration; sizeOf?: (v: V) => i64 });
```

Per core, held in the core's heap; values are heap objects (008 FR-004).

### `LruCache.prototype.get`

```ts
get(key: K): V | undefined;
```

O(1); expired entries count as absent.

### `LruCache.prototype.set`

```ts
set(key: K, value: V, ttl?: Duration): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `LruCache.prototype.has`

```ts
has(key: K): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `LruCache.prototype.delete`

```ts
delete(key: K): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `LruCache.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `LruCache.prototype.size`

```ts
readonly size: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `LruCache.prototype.bytes`

```ts
readonly bytes: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `LruCache.prototype.getOrLoad`

```ts
getOrLoad(key: K, load: (key: K) => Promise<V>, ttl?: Duration): Promise<V>;
```

Concurrent loads of the same key on the core share one promise.

### `LruCache.prototype.stats`

```ts
stats(): { hits: i64; misses: i64; evictions: i64; expirations: i64 };
```

Behaviour as described; errors carry the stable codes of this specification.

### `cache.local`

```ts
function local<K, V>(name: string, options: LruOptions<V>): () => LruCache<K, V>;
```

One `LruCache` per core, created lazily, with metrics named after `name` (053).

### `cache.memo`

```ts
function memo<A extends Sendable[], R>(f: (...args: A) => Promise<R>, options: { ttl: Duration; maxEntries?: i64; key?: (...args: A) => string }): (...args: A) => Promise<R>;
```

Memoizes per core.

### `cache.redis`

```ts
function redis<V>(client: Redis, options: { prefix: string; ttl: Duration }): RemoteCache<V>;
```

A shared cache in Redis with values serialized by the generated MessagePack codec (027).

### `RemoteCache.prototype.get`

```ts
get(key: string): Promise<V | undefined>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `RemoteCache.prototype.set`

```ts
set(key: string, value: V, ttl?: Duration): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `RemoteCache.prototype.delete`

```ts
delete(key: string): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `RemoteCache.prototype.getOrLoad`

```ts
getOrLoad(key: string, load: () => Promise<V>, ttl?: Duration): Promise<V>;
```

With a per-core local layer of 1 s to absorb bursts.
