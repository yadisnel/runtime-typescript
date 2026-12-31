# Contract: `rt:cache`

Exports of `rt:cache`.

### `LruCache`

```ts
constructor(options: { maxEntries?: i64; maxBytes?: i64; ttl?: Duration; sizeOf?: (v: V) => i64 });
```

A cache is of one core, in the heap of the core, and its values are heap objects. It takes out the values that
nobody has used for longest when it has more than `maxEntries`, or when they have more than `maxBytes` together, which
`sizeOf` counts. Without either limit it keeps 10,000 entries. A value is good for `ttl`, and for ever without it.

Keys with the same value are the same key, and a type that cannot be a key of a `HashMap` cannot be one here.

A limit under 1, a `ttl` that is not positive and `maxBytes` without `sizeOf` are a `RangeError` with the code
`ERR_OUT_OF_RANGE`.

### `LruCache.prototype.get`

```ts
get(key: K): V | undefined;
```

O(1). The value becomes the last one that somebody used. A value that expired counts as absent.

### `LruCache.prototype.set`

```ts
set(key: K, value: V, ttl?: Duration): void;
```

Keeps the value for `ttl`, or for the time of the cache. A value that has more than `maxBytes` alone is not kept, and the one
that the key had goes out.

### `LruCache.prototype.has`

```ts
has(key: K): boolean;
```

Whether there is a value that has not expired. It does not count as a use, nor in `stats`.

### `LruCache.prototype.delete`

```ts
delete(key: K): boolean;
```

Forgets the value and says whether there was one. A load of the key that has not ended is not kept.

### `LruCache.prototype.clear`

```ts
clear(): void;
```

Forgets every value. The loads that have not ended are not kept.

### `LruCache.prototype.size`

```ts
readonly size: i64;
```

How many entries it has. One that expired is among them until somebody asks for it or it goes out.

### `LruCache.prototype.bytes`

```ts
readonly bytes: i64;
```

The bytes of the values together, as `sizeOf` counts them, and 0 without it.

### `LruCache.prototype.getOrLoad`

```ts
getOrLoad(key: K, load: (key: K) => Promise<V>, ttl?: Duration): Promise<V>;
```

The value of the key, or the one that `load` gives, which the cache keeps. The calls on the core that come before `load` ends
wait for the same one. An error goes to all of them and is not kept. Neither is a value whose key got a `set`, a `delete`
or a `clear` while it was loading. A load goes on when the request that began it ends.

### `LruCache.prototype.stats`

```ts
stats(): { hits: i64; misses: i64; evictions: i64; expirations: i64 };
```

What `get` and `getOrLoad` found, and the values that went out for a limit or for their time, since the cache began.

### `cache.local`

```ts
function local<K, V>(name: string, options: LruOptions<V>): () => LruCache<K, V>;
```

One `LruCache` per core, which the core makes the first time that it calls the function, with metrics named after `name`.
Two caches with one name are an `Error`.

### `cache.memo`

```ts
function memo<A extends unknown[], R, K = A>(f: (...args: A) => Promise<R>, options: { ttl: Duration; maxEntries?: i64; key?: (...args: A) => K }): (...args: A) => Promise<R>;
```

Keeps what `f` gives, per core. The calls that come together with the same arguments wait for one result, and an error is not
kept. The arguments are the key, by their values. When their types cannot be a key, as those of a list, the program does not
compile until `key` gives another one.

### `cache.redis`

```ts
function redis<V>(client: Redis, options: { prefix: string; ttl: Duration }): RemoteCache<V>;
```

A shared cache in Redis with values serialized by the generated MessagePack codec. The key in the server is `prefix` followed by the key. A value of another type, which another version of the program wrote, counts as one that is not there.

### `RemoteCache.prototype.get`

```ts
get(key: string): Promise<V | undefined>;
```

The value of the key in the server, and `undefined` when it is not there. An error of the client is that of `rt:redis`.

### `RemoteCache.prototype.set`

```ts
set(key: string, value: V, ttl?: Duration): Promise<void>;
```

Keeps `value` for `ttl`, or for that of the options.

### `RemoteCache.prototype.delete`

```ts
delete(key: string): Promise<void>;
```

Takes the key out of the server.

### `RemoteCache.prototype.getOrLoad`

```ts
getOrLoad(key: string, load: () => Promise<V>, ttl?: Duration): Promise<V>;
```

The value of the key, or the one that `load` gives, which the server keeps. The calls on one core that come together wait for the same answer, and the core gives it again for 1 s without asking the server, or for `ttl` when it is shorter. A `set` or a `delete` of another core or process is seen when that second ends.

What `load` gives does not replace what a `set` has written meanwhile. After a `delete` on the same core it is not written either;
the core does not hear of one in another core or process, and what was loading stays for `ttl`.
