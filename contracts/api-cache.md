# Contract: the data cache and partial prerendering

Exports of `rt:cache`, route exports and configuration.

### `cached`

```ts
function cached<A extends Sendable[], R extends Serializable>(f: (...args: A) => Promise<R> | R, options?: { life?: CacheLife; tags?: string[] | ((...args: A) => string[]); key?: (...args: A) => string }): (...args: A) => Promise<R>;
```

The equivalent of Next.js `"use cache"` on a function: the result is stored per core under a key of the function and its arguments, with the life and tags given; a cached call inside a request whose result is fresh adds no I/O.

A result that is made of others, without a `life` of its own, has the shortest `stale`, `revalidate` and `expire` of the
default life and of those others. A `life` in the options is the one that counts.

### `cachedComponent`

```ts
function cachedComponent<P extends Serializable>(component: Component<P>, options?: { life?: CacheLife; tags?: string[] | ((props: P) => string[]) }): Component<P>;
```

Caches the rendered HTML bytes of a server component by its props, with what it puts in the head. The component does not see the contexts around it, which are not part of the key. The language of the page is: what `useT` writes is kept once for each one. The script and the modules of its islands go in the head of the page, once. Besides, a cached component whose inputs are known at build time is part of the static shell.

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

Marks every entry with the tag stale on every core, and on every process when a backend is set; the next read serves the stale value and refreshes it in the background. With a `profile`, nobody gets the stale value after its `expire`. A result that is being made waits for the new value of the stale ones that it takes, since it is kept with them; it takes the stale one when the new one fails. A result that was being made when one of its tags changed is made again before anyone gets it, three times at most; the third is given and not kept.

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

With `redis` or `nats`, the processes tell each other the tags that change through the channel `rt.cache.tags` of the server of `REDIS_URL` or `NATS_URL`, or of the local one when the variable is not set. The change of the process that makes it does not wait for the others: each one applies it when the message comes. One that loses its connection takes all its results with a tag as stale and every path as changed, because it does not know what it missed. A server that cannot be told goes to the log, and `revalidateTag` and `updateTag` do not fail for it. What a script changes gets to the others too, and to the URL of `cdn_purge`. What the program of `rt test` changes stays in it.

### `partial prerendering`

```ts
export const prerender = "partial";
```

Route export: at build time the route renders its static shell (layouts, cached components, everything outside a `Suspense` that reads request data) into `.rt_pages`; per request the server sends the shell from memory at once and streams the `Suspense` holes in the same response.

A `Suspense` is a hole when its content reads the request or calls `connection()`, and the shell has its `fallback`. What is outside of every `Suspense` cannot read the request: it stops the build at the export. A page without holes is a whole page of the build. For each request with holes the server renders the page again and sends only what goes in them, with `Cache-Control: private, no-cache`.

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

The times are those of the page's `revalidate`, or the shortest ones of its cached pieces. A browser asks each time: the header is `public, max-age=0, s-maxage=<revalidate>, stale-while-revalidate=<expire - revalidate>`, in seconds, with a year when the page never expires. A page without any time has `max-age=0, must-revalidate`. A tag in a header is percent-encoded.

### `rt build --static`

```ts
rt build --static [--out dist/static]
```

Static export: every route whose output does not depend on the request is written as HTML with its islands and assets to a folder for any static host; a route that needs the server makes the export fail with its name and reason.

The build makes every page whole, also one with `prerender = "partial"` or without `prerender`. The page of `/posts/first` goes to `posts/first/index.html`, the assets go to `_a/`, and `sitemap.ts`, `robots.ts` and `manifest.ts` give their files. What the page sets in its headers is lost, since the host writes its own.

The error `build::static` is for a route that exports a function for a method, a middleware, a server function, a page with `prerender = false`, a route of a host and an `opengraph-image.tsx`, which a server draws: a site of files has its PNG in `public/`. A page that reads the request fails as any page of the build does. rt empties `dist/static` before it writes the site; in a folder given with `--out` it leaves the other files.
