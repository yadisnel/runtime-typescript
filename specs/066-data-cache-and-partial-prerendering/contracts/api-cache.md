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

Caches the rendered HTML bytes of a server component by its props; a cached component whose inputs are known at build time is part of the static shell (FR-006).

### `cacheLife`

```ts
type CacheLife = "seconds" | "minutes" | "hours" | "days" | "weeks" | "max" | { stale?: Duration; revalidate?: Duration; expire?: Duration };
```

Profiles with the meaning of Next.js `cacheLife`: `stale` (served without checking), `revalidate` (refreshed in the background after), `expire` (never served after); custom profiles in `rt.toml` `[cache.profiles]`.

### `cacheTag`

```ts
function cacheTag(...tags: string[]): void;
```

Adds tags to the entry being computed, from inside a cached function or component.

### `revalidateTag`

```ts
function revalidateTag(tag: string, profile?: CacheLife): Promise<void>;
```

Marks every entry with the tag stale on every core, and on every process when a backend is set; the next read serves the stale value and refreshes it in the background.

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

### `partial prerendering`

```ts
export const prerender = "partial";
```

Route export: at build time the route renders its static shell (layouts, cached components, everything outside a `Suspense` that reads request data) into `.rt_pages`; per request the server sends the shell from memory at once and streams the `Suspense` holes (section 8.3) in the same response.

### `draftMode`

```ts
function draftMode(ctx: Ctx): { isEnabled: boolean; enable(): void; disable(): void };
```

Preview of unpublished content: a signed cookie that makes the request bypass the static shell and every cache, for CMS previews.

### `cache headers`

```ts
Cache-Control and Surrogate-Key on page and query responses
```

Pages served from a shell or a cached render get `Cache-Control` from their profile (`s-maxage`, `stale-while-revalidate`) and a `Surrogate-Key` and `Cache-Tag` header with their tags, so CDNs can purge by tag; `[cache] cdn_purge` names a webhook that `revalidateTag` calls.

### `rt build --static`

```ts
rt build --static [--out dist/static]
```

Static export: every route whose output does not depend on the request is written as HTML with its islands and assets to a folder for any static host; a route that needs the server makes the export fail with its name and reason.
