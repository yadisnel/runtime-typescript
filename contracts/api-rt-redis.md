# Contract: `rt:redis`

Exports of `rt:redis`.

### `redis.channels`

```ts
function channels<T>(client: Redis): ChannelBackend<T>;
```

The backend with which a `channel` of `rt:core` reaches the processes that use the same server.

### `redis.connect`

```ts
function connect(url?: string, options?: { tls?: TlsClientOptions; poolSize?: i32; database?: i32; username?: string; password?: string; sentinel?: { master: string; nodes: string[] }; cluster?: boolean }): Redis;
```

RESP3 client with a per-core pool (default 2 connections per core) for commands and one connection per core for subscriptions; `redis://`, `rediss://` and `unix://` URLs; Redis 7 and later, Valkey 8 and later; Sentinel and Cluster with slot routing and `MOVED`/`ASK` handling.

When a connection is lost, the commands that did not leave go to another one, and those that the server may have run fail.
In a cluster the first key of a command decides its node. A command is sent again at most 16 times: at once after `MOVED`
and `ASK`, and after 10 ms, doubled each time up to one second, after `TRYAGAIN` and `CLUSTERDOWN`. With Sentinel, the
server that a Sentinel names must answer `master` to `ROLE`, and gets the user and the password, which no Sentinel does.

A command without a key goes to the first master of the cluster, so `scan` gives the keys of that node. With Sentinel and
in a cluster, a command that did not leave because its server does not answer, or that a server which is no longer the
master refused with `READONLY`, looks for the new one for up to 10 seconds.

The URL is `redis://127.0.0.1:6379` when the program gives none, and the options win over it. A connection starts when a
command needs it, and has 10 seconds for that. A command that waits in the server, as `BLPOP`, has a connection of its own.

### `Redis.prototype.get`

```ts
get(key: string): Promise<string | null>;
```

Pipelined automatically with other commands of the same core in the same tick.

### `Redis.prototype.getBytes`

```ts
getBytes(key: string): Promise<Bytes | null>;
```

The value of `key` as its bytes, or `null` when the key does not exist. A key of another type is a `RedisError` with the message of the server.

### `Redis.prototype.set`

```ts
set(key: string, value: string | Bytes, options?: { ex?: Duration; nx?: boolean; xx?: boolean; keepTtl?: boolean; get?: boolean }): Promise<string | null>;
```

Gives `key` the value. `ex` is the time that it lasts and `keepTtl` keeps the one it had; `nx` sets only a key that does not
exist and `xx` only one that does, and both together are `ERR_REDIS_CONFIG`. The answer is `OK`, or `null` when nothing was
set; with `get` it is the value that the key had.

### `Redis.prototype.del`

```ts
del(...keys: string[]): Promise<i64>;
```

Deletes the keys and gives how many existed.

### `Redis.prototype.exists`

```ts
exists(...keys: string[]): Promise<i64>;
```

How many of the keys exist. One that is named twice counts twice.

### `Redis.prototype.expire`

```ts
expire(key: string, ttl: Duration): Promise<boolean>;
```

Gives `key` the time that it has left, in milliseconds rounded up. `false` when the key does not exist.

### `Redis.prototype.ttl`

```ts
ttl(key: string): Promise<Duration | null>;
```

The time that `key` has left; `null` when it has no limit or does not exist.

### `Redis.prototype.incr`

```ts
incr(key: string): Promise<i64>;
```

Adds 1 to the integer of `key`, 0 when it does not exist, and gives the result.

### `Redis.prototype.incrBy`

```ts
incrBy(key: string, n: i64): Promise<i64>;
```

Adds `n` to the integer of `key`, 0 when it does not exist, and gives the result.

### `Redis.prototype.decr`

```ts
decr(key: string): Promise<i64>;
```

Takes 1 from the integer of `key`, 0 when it does not exist, and gives the result.

### `Redis.prototype.mget`

```ts
mget(...keys: string[]): Promise<(string | null)[]>;
```

The value of each key, in the same order, with `null` for one that does not exist or is not a text.

### `Redis.prototype.mset`

```ts
mset(pairs: [string, string][]): Promise<void>;
```

Gives each key its value, all at once.

### `Redis.prototype.hget`

```ts
hget(key: string, field: string): Promise<string | null>;
```

The value of `field` in the hash, or `null` when one of them does not exist.

### `Redis.prototype.hset`

```ts
hset(key: string, fields: [string, string][]): Promise<i64>;
```

Sets the fields of the hash and gives how many are new.

### `Redis.prototype.hgetall`

```ts
hgetall(key: string): Promise<HashMap<string, string>>;
```

The fields of the hash with their values, empty when the key does not exist.

### `Redis.prototype.hdel`

```ts
hdel(key: string, ...fields: string[]): Promise<i64>;
```

Takes the fields out of the hash and gives how many it had.

### `Redis.prototype.hincrBy`

```ts
hincrBy(key: string, field: string, n: i64): Promise<i64>;
```

Adds `n` to the integer of `field`, 0 when it does not exist, and gives the result.

### `Redis.prototype.lpush`

```ts
lpush(key: string, ...values: string[]): Promise<i64>;
```

Adds the values one by one at the start of the list, so that the last one ends first, and gives its length.

### `Redis.prototype.rpush`

```ts
rpush(key: string, ...values: string[]): Promise<i64>;
```

Adds the values at the end of the list and gives its length.

### `Redis.prototype.lpop`

```ts
lpop(key: string): Promise<string | null>;
```

Takes out the first value of the list; `null` when there is none.

### `Redis.prototype.rpop`

```ts
rpop(key: string): Promise<string | null>;
```

Takes out the last value of the list; `null` when there is none.

### `Redis.prototype.blpop`

```ts
blpop(keys: string[], timeout: Duration): Promise<[string, string] | null>;
```

Takes out the first value of the first list that has one, with the name of its key, and waits for it up to `timeout`; `null`
when none came. A time of zero waits without a limit.

### `Redis.prototype.lrange`

```ts
lrange(key: string, start: i64, stop: i64): Promise<string[]>;
```

The values from `start` to `stop`, both included. A negative index counts from the end.

### `Redis.prototype.llen`

```ts
llen(key: string): Promise<i64>;
```

The length of the list, 0 when the key does not exist.

### `Redis.prototype.sadd`

```ts
sadd(key: string, ...members: string[]): Promise<i64>;
```

Adds the members to the set and gives how many are new.

### `Redis.prototype.srem`

```ts
srem(key: string, ...members: string[]): Promise<i64>;
```

Takes the members out of the set and gives how many it had.

### `Redis.prototype.smembers`

```ts
smembers(key: string): Promise<string[]>;
```

The members of the set, in no order.

### `Redis.prototype.sismember`

```ts
sismember(key: string, member: string): Promise<boolean>;
```

Whether the set has `member`.

### `Redis.prototype.zadd`

```ts
zadd(key: string, members: [f64, string][]): Promise<i64>;
```

Gives each member its score and gives how many members are new.

### `Redis.prototype.zrange`

```ts
zrange(key: string, start: i64, stop: i64, options?: { withScores?: boolean; rev?: boolean; byScore?: boolean }): Promise<string[] | [string, f64][]>;
```

The members from `start` to `stop`, both included, by their place in the order of the scores. With `byScore` the limits are
scores, `rev` goes from the greatest and `withScores` gives each member with its score.

### `Redis.prototype.zrem`

```ts
zrem(key: string, ...members: string[]): Promise<i64>;
```

Takes the members out of the sorted set and gives how many it had.

### `Redis.prototype.zscore`

```ts
zscore(key: string, member: string): Promise<f64 | null>;
```

The score of `member`, or `null` when the set does not have it.

### `Redis.prototype.zincrBy`

```ts
zincrBy(key: string, n: f64, member: string): Promise<f64>;
```

Adds `n` to the score of `member`, 0 when the set does not have it, and gives the result.

### `Redis.prototype.scan`

```ts
scan(options?: { match?: string; count?: i64; type?: string }): AsyncIterable<string>;
```

The keys of the server that fit `match` and are of the type `type`, page by page. `count` is how many the server looks at for
each page. A key that is there from the start to the end comes at least once, and may come twice.

### `Redis.prototype.publish`

```ts
publish(channel: string, message: string | Bytes): Promise<i64>;
```

Sends `message` to the subscribers of `channel` and gives how many received it.

### `Redis.prototype.subscribe`

```ts
subscribe(...channels: string[]): AsyncIterable<{ channel: string; message: string }>;
```

The subscription starts with the loop and ends with it. When the connection is lost the loop throws its error, since the
messages of that time do not come back. A loop that leaves 64 MiB of messages without reading, with their
channels and the memory that holds each one, gets `ERR_REDIS_SLOW_SUBSCRIBER`. A channel that the user of the server may
not hear throws `ERR_REDIS_REPLY`.

### `Redis.prototype.psubscribe`

```ts
psubscribe(...patterns: string[]): AsyncIterable<{ channel: string; pattern: string; message: string }>;
```

The messages of the channels that fit one of the patterns, on a connection of its own that ends with the loop.

### `Redis.prototype.xadd`

```ts
xadd(key: string, id: string, fields: [string, string][], options?: { maxLen?: i64 }): Promise<string>;
```

Adds an entry to the stream and gives its id. The id `*` lets the server choose it, and `maxLen` drops the oldest entries over
that number.

### `Redis.prototype.xread`

```ts
xread(streams: [string, string][], options?: { count?: i64; block?: Duration }): Promise<StreamEntries>;
```

The entries of each stream after the id that goes with its name, up to `count` for each one. With `block` it waits that long
for one to come, or without a limit when it is zero; without any the list is empty.

### `Redis.prototype.xreadgroup`

```ts
xreadgroup(group: string, consumer: string, streams: [string, string][], options?: { count?: i64; block?: Duration }): Promise<StreamEntries>;
```

What `xread` gives, for a consumer of a group: with the id `>` the entries that no other consumer has, which stay pending
until `xack`.

### `Redis.prototype.xack`

```ts
xack(key: string, group: string, ...ids: string[]): Promise<i64>;
```

Tells the group that the entries are done and gives how many were pending.

### `Redis.prototype.eval`

```ts
eval(script: string, keys: string[], args: string[]): Promise<RespValue>;
```

Runs a script of Lua in the server, with `keys` in `KEYS` and `args` in `ARGV`, and gives its reply.

### `Redis.prototype.script`

```ts
script(source: string): RedisScript;
```

A script that `run` sends by its digest, and whole only when the server does not have it yet.

### `Redis.prototype.pipeline`

```ts
pipeline(): RedisPipeline;
```

Commands that `exec` sends together, each one with its own reply. Those of other clients may run between them.

### `Redis.prototype.multi`

```ts
multi(): RedisTransaction;
```

Commands that `exec` runs in a transaction, with none of another client between them.

### `Redis.prototype.watch`

```ts
watch(...keys: string[]): Promise<Redis>;
```

A client on a connection of its own that watches the keys. The `exec` of its `multi` gives `null` when one of them changed.
`close` ends that connection only.

### `Redis.prototype.command`

```ts
command(args: (string | Bytes | i64)[]): Promise<RespValue>;
```

`RespValue` is `null | boolean | i64 | f64 | string | Bytes | RedisError | RespValue[]`. A map is an array of pairs, and an
error is only among the replies of several commands. A command that changes the connection, as `SELECT`, `WATCH` or
`SUBSCRIBE`, throws `ERR_REDIS_COMMAND`.

### `Redis.prototype.ping`

```ts
ping(): Promise<string>;
```

`PONG`, from a server that answers.

### `Redis.prototype.close`

```ts
close(): Promise<void>;
```

Closes the connections of the client, or only its own one for the client that `watch` gives.

### `RedisScript.prototype.run`

```ts
run(keys: string[], args: string[]): Promise<RespValue>;
```

`EVALSHA` with `EVAL` fallback on `NOSCRIPT`.

### `RedisPipeline.prototype.exec`

```ts
exec(): Promise<RespValue[]>;
```

Commands are added with the same methods as `Redis`, but `getBytes`, `scan`, `script`, `ping`, `watch` and
the subscriptions. The reply of a command
that failed is its `RedisError`.

### `RedisTransaction.prototype.exec`

```ts
exec(): Promise<RespValue[] | null>;
```

`MULTI`/`EXEC`; `null` when a key of `Redis.prototype.watch` changed. A command that the server does not accept stops them all and
throws its error.

### `RedisError`

```ts
class RedisError extends Error { code: string; serverMessage: string }
```

A command that failed. `code` is one of the codes of this contract and `serverMessage` what the server said, empty when it
said nothing.
