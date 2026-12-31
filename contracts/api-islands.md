# Contract: islands and static pages

Exports of `rt:ui` for islands and the route exports for static pages.

### `island`

```ts
function island<P extends Serializable>(component: Component<P>, options?: { load?: "load" | "visible" | "idle" | "interaction" | "never"; name?: string }): Component<P>;
```

Marks a component as interactive: the server renders its HTML inside `<rt-island>` with its serialized props; the client loads its JavaScript by `load` strategy (`load` default, `visible` with IntersectionObserver, `idle` with `requestIdleCallback`, `interaction` on first pointer or focus) and hydrates by claiming the existing nodes (section 8.4).

### `claim`

```ts
function claim(id: string): HTMLElement;
```

Client runtime: returns the island root the server rendered, without recreating it (section 8.2).

### `ActionState`

```ts
interface ActionState<O> { pending: () => boolean; error: () => Error | undefined; result: () => O | undefined }
```

How the calls of an action go: whether one is under way, and the error or the result of the last one.

### `ActionCall`

```ts
type ActionCall<I, O> = [call: (input: I) => Promise<O>, state: ActionState<O>];
```

The function that calls an action, and the state of its calls.

### `useAction`

```ts
function useAction<I, O>(action: Action<I, O>): ActionCall<I, O>;
```

Calls a server action from an island and re-runs the loaders and queries it invalidates. The result is a pair, as the
one of `resource`: strict mode has no function with properties.

### `useQuery`

```ts
function useQuery<I, O>(query: Query<I, O>, input: () => I): Resource<O>;
```

Calls a server query from an island with ETag caching. While the server writes the island, the query is called there with
the request of the page.

### `useStream`

```ts
function useStream<I, O>(stream: Stream<I, O>, input: () => I): () => O[];
```

Subscribes to a server stream, whose values come as server-sent events. When the connection is lost, or the server is away, the
browser connects again. An answer with an error is thrown where the values are read, for the nearest `ErrorBoundary`.

### `navigate`

```ts
function navigate(url: string, options?: { replace?: boolean }): Promise<void>;
```

Client navigation: fetches the target page and swaps the body, keeping islands whose ids persist; falls back to a full load.

### `prerender`

```ts
export const prerender: true | "partial" = true;
```

Route export that prerenders the page at build time. With `true` it is the whole page; with `"partial"`, its shell, as `api-cache.md` describes in `partial prerendering`. The value is written in the file, for the build to know it.

The page is made for no request. `ctx.url` and `ctx.method` are those of its own address, whose site is `build.site` of `rt.toml`. What is of one request, as `ctx.cookies` or `ctx.headers`, throws `ERR_NO_REQUEST`, which stops the build at the export. So does an answer that is not a 200, and a page with its whole address in a project without `build.site`.

The answer has the `ETag` of the form that the client takes and, when the page sets no other, `Cache-Control: max-age=0, must-revalidate`. Its Content Security Policy has the hashes of its scripts and styles. `rt dev` and `rt run` make the page for each request, and so does draft mode. The client router, which asks for what the layouts on the screen have inside, gets that part made for its request.

### `revalidate`

```ts
export const revalidate = "10m";
```

Route export: prerendered at build time and regenerated on each core at most once per period, in the background, serving the previous copy meanwhile.

The period is a text such as `"10m"` or a `Duration`, longer than zero. The first request of the page in a core makes it again behind the answer, since the copy of the build may be old. A page that fails leaves the previous copy, and the core tries again after the period. The answer says the period to the caches between the server and the browser, as `cache headers` of `api-cache.md` describes.

### `paths`

```ts
export const paths: () => Promise<P[]> | P[];
```

For dynamic static routes (`[id].tsx`): the parameter sets to prerender, evaluated with `comptime`. A page with parameters and without `paths` is an error of the build. The page of a parameter that `paths` does not give is made for each request.
