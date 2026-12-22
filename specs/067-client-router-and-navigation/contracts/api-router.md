# Contract: the client router and route conventions

Exports of `rt:ui` and route file conventions.

### `Link`

```ts
function Link(props: { href: TypedHref; prefetch?: "viewport" | "hover" | "none"; replace?: boolean; scroll?: boolean; children: JSX.Element } & JSX.AnchorHTMLAttributes): JSX.Element;
```

An `<a>` that works without JavaScript; with the client router it navigates softly and prefetches by default when it enters the viewport, through the Speculation Rules API where the browser supports it and `fetch` otherwise.

### `TypedHref`

```ts
type TypedHref = RoutePath | `${RoutePath}?${string}` | `${RoutePath}#${string}`;
```

Generated from the route tree: a link to a route that does not exist is a type error (`route::unknown-href`).

### `href`

```ts
function href<P extends RoutePattern>(pattern: P, params: ParamsOf<P>, query?: HashMap<string, string | i64>): TypedHref;
```

Builds a typed URL from a route pattern and its parameters.

### `useRouter`

```ts
function useRouter(): { navigate(href: TypedHref, options?: { replace?: boolean; scroll?: boolean }): Promise<void>; back(): void; forward(): void; refresh(): Promise<void>; prefetch(href: TypedHref): void };
```

Island hook; `refresh` re-runs the loaders of the current page and keeps island state.

### `usePathname`

```ts
function usePathname(): () => string;
```

Signal of the current path.

### `useSearchParams`

```ts
function useSearchParams<Q>(): () => Q;
```

Signal of the query decoded into `Q` with the validator of 048.

### `useParams`

```ts
function useParams<P>(): () => P;
```

As described.

### `soft navigation`

```ts
client router
```

Navigations between pages fetch only the changed route segments as streamed HTML and swap them, keeping the shared layouts and their islands mounted, restoring scroll positions on back and forward, and announcing the new title to screen readers.

### `_loading.tsx`

```ts
src/routes/**/_loading.tsx
```

Wraps the page of its folder in a `Suspense` with this fallback, shown at once on navigation.

### `_not-found.tsx`

```ts
src/routes/**/_not-found.tsx
```

Rendered with status 404 when `notFound()` is called below it or no route matches.

### `_forbidden.tsx`

```ts
src/routes/**/_forbidden.tsx
```

Rendered with status 403 when `forbidden()` is called.

### `_unauthorized.tsx`

```ts
src/routes/**/_unauthorized.tsx
```

Rendered with status 401 when `unauthorized()` is called.

### `_global-error.tsx`

```ts
src/routes/_global-error.tsx
```

Replaces the root layout when the root layout itself fails.

### `_template.tsx`

```ts
src/routes/**/_template.tsx
```

Like a layout, but re-created on every navigation (fresh island state).

### `notFound`

```ts
function notFound(): never;
```

Callable in loaders, pages and server functions.

### `forbidden`

```ts
function forbidden(): never;
```

As described.

### `unauthorized`

```ts
function unauthorized(): never;
```

As described.

### `parallel routes`

```ts
src/routes/**/@slot/…, _default.tsx
```

A layout receives each `@slot` folder as a prop rendered side by side; `_default.tsx` is the slot's fallback when the URL does not match a page in it.

### `intercepting routes`

```ts
src/routes/**/(.)segment/…, (..)segment, (...)segment
```

During soft navigation a matching intercepting route renders instead of the target (a modal over the feed); a full load renders the target page.

### `view transitions`

```ts
export const viewTransition = true; // or <Link viewTransition>
```

Soft navigations run inside `document.startViewTransition` where supported, with `view-transition-name` from components.
