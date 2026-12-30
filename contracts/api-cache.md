# Contract: the data cache and partial prerendering

Exports of `rt:cache` added by this specification, route exports and configuration.

### `cached`

```ts
function cached<A extends Sendable[], R extends Serializable>(f: (...args: A) => Promise<R> | R, options?: { life?: CacheLife; tags?: string[] | ((...args: A) => string[]); key?: (...args: A) => string }): (...args: A) => Promise<R>;
```

The equivalent of Next.js `"use cache"` on a function (D-040): the result is stored per core under a key of the function and its arguments, with the life and tags given; a cached call inside a request whose result is fresh adds no I/O.

### `cachedComponent`

```ts
function cachedComponent<P extends Serializable>(component: Component<P>, options?: { life?: CacheLife; tags?: string[] | ((props: P) => string[]) }): Component<P>;
```

Caches the rendered HTML bytes of a server component by its props, with what it puts in the head. The component does not see the contexts around it, which are not part of the key. Besides, a cached component whose inputs are known at build time is part of the static shell (FR-006).

### `CacheLife`

```ts
type CacheLife = "seconds" | "minutes" | "hours" | "days" | "weeks" | "max" | { stale?: Duration; revalidate?: Duration; expire?: Duration } | { profile: string };
```

Profiles with the meaning of Next.js `cacheLife`: `stale` (served without checking), `revalidate` (refreshed in the background after), `expire` (never served after); custom profiles in `rt.toml` `[cache.profiles]`, asked for with `{ profile: "news" }`.

| Profile | `stale` | `revalidate` | `expire` |
|---|---|---|---|
| none given | 5 min | 15 min | never |
| `seconds` | 30 s | 1 s | 1 min |
| `minutes` | 5 min | 1 min | 1 h |
| `hours` | 5 min | 1 h | 1 day |
| `days` | 5 min | 1 day | 7 days |
| `weeks` | 5 min | 7 days | 30 days |
| `max` | 5 min | 30 days | 365 days |

A life that gives a part takes the others from the first row, cut at its `expire`. A name that `rt.toml` does not have throws `ERR_CACHE_PROFILE`; a negative time, or an `expire` that is not longer than `revalidate`, throws a `RangeError` with `ERR_OUT_OF_RANGE`.

### `cacheTag`

```ts
function cacheTag(...tags: string[]): void;
```

Adds tags to the entry being computed, from inside a cached function or component; elsewhere it throws `ERR_CACHE_TAG_CONTEXT`. A result has the tags of the cached results that it was made from too.

### `revalidateTag`

```ts
function revalidateTag(tag: string, profile?: CacheLife): Promise<void>;
```

Marks every entry with the tag stale on every core, and on every process when a backend is set; the next read serves the stale value and refreshes it in the background. With a `profile`, nobody gets the stale value after its `expire`. A result that was being made when one of its tags changed is made again before anyone gets it, three times at most; the third is given and not kept.

### `updateTag`

```ts
function updateTag(tag: string): Promise<void>;
```

Read-your-own-writes inside a server action: expires the tagged entries so the next read in this and later requests waits for fresh data; outside an action it throws `ERR_UPDATE_TAG_CONTEXT`.

### `revalidatePath`

```ts
function revalidatePath(path: string, kind?: "page" | "layout"): Promise<void>;
```

Invalidates the cached shell and the cached components of a route (and of its children for `layout`).

The requests of `path` that begin after it take no result of `cached` or `cachedComponent` from before: the first one makes them again, for every path that has them. It counts on every core, and on every process when a backend is set. `path` is one of the application, such as `/blog/first`, or that of a route file, such as `/blog/[slug]`, which is for all its pages. A text that does not start with one `/` throws a `TypeError` with `ERR_INVALID_PATH`. A core remembers 10,000 paths and 1,000 of route files; with more of them, every path is taken as changed.

### `connection`

```ts
function connection(): Promise<void>;
```

Marks the code after it as request-time work, so it is never placed in the static shell; reading `ctx.cookies`, `ctx.headers` or the query does the same.

### `[cache]`

```ts
[cache] backend = "core" | "redis" | "nats"; max_bytes = "256MiB"; [cache.profiles.<name>] stale, revalidate, expire
```

Configuration: per-core memory limit with LRU eviction, the invalidation backend, and named profiles.

With `redis` or `nats`, the processes tell each other the tags that change through the channel `rt.cache.tags` of the server of `REDIS_URL` or `NATS_URL`, or of the local one when the variable is not set. The change of the process that makes it does not wait for the others: each one applies it when the message comes. One that loses its connection takes all its results with a tag as stale and every path as changed, because it does not know what it missed. A server that cannot be told goes to the log, and `revalidateTag` and `updateTag` do not fail for it.

### `partial prerendering`

```ts
export const prerender = "partial";
```

Route export: at build time the route renders its static shell (layouts, cached components, everything outside a `Suspense` that reads request data) into `.rt_pages`; per request the server sends the shell from memory at once and streams the `Suspense` holes (section 8.3) in the same response.

### `draftMode`

```ts
function draftMode(ctx: Ctx): { isEnabled: boolean; enable(): void; disable(): void };
```

Preview of unpublished content: a signed cookie that makes the request bypass the static shell and every cache, for CMS previews. The cookie is `__Host-rt-draft`, sealed with `RT_SECRET`; it lasts until the browser closes, and it counts from the next request on.

### `cache headers`

```ts
Cache-Control and Surrogate-Key on page and query responses
```

Pages served from a shell or a cached render get `Cache-Control` from their profile (`s-maxage`, `stale-while-revalidate`) and a `Surrogate-Key` and `Cache-Tag` header with their tags, so CDNs can purge by tag; `[cache] cdn_purge` has the URL that gets a `POST` with `{ "tags": ["<tag>"] }` for each tag that changes.

### `rt build --static`

```ts
rt build --static [--out dist/static]
```

Static export: every route whose output does not depend on the request is written as HTML with its islands and assets to a folder for any static host; a route that needs the server makes the export fail with its name and reason.
