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

Calls a server action from an island (044) and re-runs the loaders and queries it invalidates. The result is a pair, as the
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

Subscribes to a server stream over SSE or WebSocket.

### `navigate`

```ts
function navigate(url: string, options?: { replace?: boolean }): Promise<void>;
```

Client navigation: fetches the target page and swaps the body, keeping islands whose ids persist; falls back to a full load.

### `prerender`

```ts
export const prerender: true | "partial" = true;
```

Route export that prerenders the page at build time (section 8.5, where the design document calls it `estatica`).
The value `"partial"` belongs to 066 (partial prerendering); `true` prerenders the whole page.

### `revalidate`

```ts
export const revalidate = "10m";
```

Route export: prerendered at build time and regenerated on each core at most once per period, in the background, serving the previous copy meanwhile.

### `paths`

```ts
export const paths: () => Promise<P[]> | P[];
```

For dynamic static routes (`[id].tsx`): the parameter sets to prerender, evaluated with `comptime`.
