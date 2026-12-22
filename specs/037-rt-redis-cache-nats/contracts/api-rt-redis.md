# Contract: `rt:redis`

Exports of `rt:redis`.

### `redis.connect`

```ts
function connect(url?: string, options?: { tls?: TlsClientOptions; poolSize?: i32; database?: i32; username?: string; password?: string; sentinel?: { master: string; nodes: string[] }; cluster?: boolean }): Redis;
```

RESP3 client (D-027) with a per-core pool (default 2 connections per core) for commands and one connection per core for subscriptions; `redis://`, `rediss://` and `unix://` URLs; Redis 7 and later, Valkey 8 and later; Sentinel and Cluster with slot routing and `MOVED`/`ASK` handling.

When a connection is lost, the commands that did not leave go to another one, and those that the server may have run fail.
In a cluster the first key of a command decides its node. A command is sent again at most 16 times: at once after `MOVED`
and `ASK`, and after 10 ms, doubled each time up to one second, after `TRYAGAIN` and `CLUSTERDOWN`. With Sentinel, the
server that a Sentinel names must answer `master` to `ROLE`.

### `Redis.prototype.get`

```ts
get(key: string): Promise<string | null>;
```

Pipelined automatically with other commands of the same core in the same tick.

### `Redis.prototype.getBytes`

```ts
getBytes(key: string): Promise<Bytes | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.set`

```ts
set(key: string, value: string | Bytes, options?: { ex?: Duration; nx?: boolean; xx?: boolean; keepTtl?: boolean; get?: boolean }): Promise<string | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.del`

```ts
del(...keys: string[]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.exists`

```ts
exists(...keys: string[]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.expire`

```ts
expire(key: string, ttl: Duration): Promise<boolean>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.ttl`

```ts
ttl(key: string): Promise<Duration | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.incr`

```ts
incr(key: string): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.incrBy`

```ts
incrBy(key: string, n: i64): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.decr`

```ts
decr(key: string): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.mget`

```ts
mget(...keys: string[]): Promise<(string | null)[]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.mset`

```ts
mset(pairs: [string, string][]): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.hget`

```ts
hget(key: string, field: string): Promise<string | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.hset`

```ts
hset(key: string, fields: [string, string][]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.hgetall`

```ts
hgetall(key: string): Promise<HashMap<string, string>>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.hdel`

```ts
hdel(key: string, ...fields: string[]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.hincrBy`

```ts
hincrBy(key: string, field: string, n: i64): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.lpush`

```ts
lpush(key: string, ...values: string[]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.rpush`

```ts
rpush(key: string, ...values: string[]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.lpop`

```ts
lpop(key: string): Promise<string | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.rpop`

```ts
rpop(key: string): Promise<string | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.blpop`

```ts
blpop(keys: string[], timeout: Duration): Promise<[string, string] | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.lrange`

```ts
lrange(key: string, start: i64, stop: i64): Promise<string[]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.llen`

```ts
llen(key: string): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.sadd`

```ts
sadd(key: string, ...members: string[]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.srem`

```ts
srem(key: string, ...members: string[]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.smembers`

```ts
smembers(key: string): Promise<string[]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.sismember`

```ts
sismember(key: string, member: string): Promise<boolean>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.zadd`

```ts
zadd(key: string, members: [f64, string][]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.zrange`

```ts
zrange(key: string, start: i64, stop: i64, options?: { withScores?: boolean; rev?: boolean; byScore?: boolean }): Promise<string[] | [string, f64][]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.zrem`

```ts
zrem(key: string, ...members: string[]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.zscore`

```ts
zscore(key: string, member: string): Promise<f64 | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.zincrBy`

```ts
zincrBy(key: string, n: f64, member: string): Promise<f64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.scan`

```ts
scan(options?: { match?: string; count?: i64; type?: string }): AsyncIterable<string>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.publish`

```ts
publish(channel: string, message: string | Bytes): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.subscribe`

```ts
subscribe(...channels: string[]): AsyncIterable<{ channel: string; message: string }>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.psubscribe`

```ts
psubscribe(...patterns: string[]): AsyncIterable<{ channel: string; pattern: string; message: string }>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.xadd`

```ts
xadd(key: string, id: string, fields: [string, string][], options?: { maxLen?: i64 }): Promise<string>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.xread`

```ts
xread(streams: [string, string][], options?: { count?: i64; block?: Duration }): Promise<StreamEntries>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.xreadgroup`

```ts
xreadgroup(group: string, consumer: string, streams: [string, string][], options?: { count?: i64; block?: Duration }): Promise<StreamEntries>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.xack`

```ts
xack(key: string, group: string, ...ids: string[]): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.eval`

```ts
eval(script: string, keys: string[], args: string[]): Promise<RespValue>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.script`

```ts
script(source: string): RedisScript;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.pipeline`

```ts
pipeline(): RedisPipeline;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.multi`

```ts
multi(): RedisTransaction;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.command`

```ts
command(args: (string | Bytes | i64)[]): Promise<RespValue>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.ping`

```ts
ping(): Promise<string>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Redis.prototype.close`

```ts
close(): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `RedisScript.prototype.run`

```ts
run(keys: string[], args: string[]): Promise<RespValue>;
```

`EVALSHA` with `EVAL` fallback on `NOSCRIPT`.

### `RedisPipeline.prototype.exec`

```ts
exec(): Promise<RespValue[]>;
```

Commands are added with the same methods as `Redis`.

### `RedisTransaction.prototype.exec`

```ts
exec(): Promise<RespValue[] | null>;
```

`MULTI`/`EXEC`; `null` when a `WATCH`ed key changed.

### `RedisError`

```ts
class RedisError extends Error { code: string; serverMessage: string }
```

Behaviour as described; errors carry the stable codes of this specification.
