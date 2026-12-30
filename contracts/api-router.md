# Contract: the client router and route conventions

Exports of `rt:ui` and route file conventions.

### `Link`

```ts
function Link(props: { href: TypedHref; prefetch?: "viewport" | "hover" | "none"; replace?: boolean; scroll?: boolean; viewTransition?: boolean; children: JSX.Element } & JSX.AnchorHTMLAttributes): JSX.Element;
```

An `<a>` that works without JavaScript; with the client router it navigates softly and prefetches by default when it enters the viewport.

`href` has no `routing.base_path`: the `<a>` gets it before the address, and so does the action of a `Form`. The attribute
`data-rt-link` tells the router how to follow the link: the value of `prefetch`, with `replace` behind it for a link that
takes the place of the page in the history, `keep` for one with `scroll={false}` and `transition` for one with
`viewTransition`. An island writes the same `<a>`.

The router leaves to the browser a link with a `target` or with `download`, one to another site, and a click with a key held or
with another button. A page with a `Link` has the module of the router, with `data-b` when there is a `routing.base_path`; a
program without links and without `useRouter` has none of it.

A page is asked for ahead with a `fetch` of its segments, three at once and 32 waiting at most. It is used for 30 seconds,
once. Nothing is asked for ahead with `Save-Data` or on a 2G connection.

### `TypedHref`

```ts
type TypedHref = RoutePath | `${RoutePath}?${string}` | `${RoutePath}#${string}`;
```

Generated from the route tree: a link to a route that does not exist is a type error (`route::unknown-href`). The routes
are the pages, the endpoints and the files of the site, of any host. A text whose value is known only when the program runs is
refused too, except in a program without `src/routes/`, where any text is an address. `rt check` writes the same types
in `.rt/types/rt/ui/routes.d.ts` for the editor.

`RoutePath`, `RoutePattern`, `ParamsOf` and `RouteValue` (`string | number | i64`, what a parameter may be) are exported
beside it.

### `href`

```ts
function href<P extends RoutePattern>(pattern: P, params: ParamsOf<P>, query?: HashMap<string, string | i64>): TypedHref;
```

Builds a typed URL from a route pattern and its parameters: `href("/blog/:slug", { slug: "a" })`. The parameter of a
`[...rest]` is a list, with a value for each segment. Each one is encoded, and the names of the query are sorted, for a map has
no order. An empty parameter, `.` and `..` throw a `TypeError`, since they would give the address of another route.

### `useRouter`

```ts
function useRouter(): { navigate(href: TypedHref, options?: { replace?: boolean; scroll?: boolean }): Promise<void>; back(): void; forward(): void; refresh(): Promise<void>; prefetch(href: TypedHref): void };
```

Island hook; `refresh` re-runs the loaders of the current page and keeps island state. An island whose props change is
started again. The functions run in the browser, and throw while the server writes the island.

### `usePathname`

```ts
function usePathname(): () => string;
```

Signal of the current path, without `routing.base_path`.

### `useSearchParams`

```ts
function useSearchParams<Q>(): () => Q;
```

Signal of the query decoded into `Q`. The server decodes it with the validator of 048, and one that is no `Q` is a 400. The
browser reads each field as the text, the number or the boolean that its type says, or a list of them; the page of that
address has been checked by the server.

### `useParams`

```ts
function useParams<P extends object>(): () => P;
```

Signal of the parameters of the path decoded into `P`; a path whose parameters are not a `P` is a 404. A page with islands and parameters has them in
`<meta name="rt-params">`, encoded as a query, since the browser does not know the routes.

### `soft navigation`

```ts
client router
```

Navigations between pages fetch only the changed route segments as streamed HTML and swap them, keeping the shared layouts and their islands mounted, restoring scroll positions on back and forward, and announcing the new title to screen readers.

The browser does not know the routes, so it says what it has on the screen and the server finds what changes:

- Two comments, `<!--rt-s:ID-->` and `<!--/rt-s:ID-->`, are around what each layout gets as `children`. The `ID` is a hash of the
  file of the layout, of every module that it needs and of the version of rt, and after it the values of the parameters in
  the path of its folder, each one with a `/` before it and encoded as in a URL. A layout under `[team]` has one for each team.
- The content of a slot has them too. Its `ID` is the one of its layout, `@`, the name of the slot, `:` and what the slot shows:
  the hash of the file of its page, the values of the path and the query. A layout inside a slot has no marks of its own.
- The layouts of the page of an error have no values of the path. Those of a folder with parameters have no marks there.
- The router asks for the address of the link with `_rt_segments` in its query, whose value has those marks from the
  outside in, with commas between them, encoded once. The program never sees that name in `ctx.url` nor in `ctx.query`.
- The server compares the list with the layouts of the new page. It leaves out the ones at the start that are equal, and what
  goes is all that the last of them has inside, with the slots of those layouts that show something else. A `_template.tsx` is
  made again on each navigation, so nothing below the first one is left out.
- An error page that goes outside one of those layouts takes its place, so the layout around the error page is the last one.
- The answer has the status and the headers of the page and the header `rt-segment` with the `ID` of the last of those layouts.
  Its body begins with the head of the page in a `<template data-rt-head>`, and then comes a `<template data-rt-parts>` with each
  part that changes and its marks around it. What waits comes after them as in a whole page, each `Suspense` in a
  `<template id="tN">` for the place `sN`, without the scripts that would put it there. A part of the head that comes late is in
  another `<template data-rt-head>`. A line feed ends each chunk, so that the router knows that its elements are whole.
- In a whole page with marks, `<!--rt-h-->` and `<!--/rt-h-->` are around what its components, its metadata and its styles give
  the head. The router takes out of there what the new page does not have. Scripts, `<style>` and style sheets stay, because
  they may be of what is still on the screen. The rest of the head is of the layouts.
- When no layout is shared, or one of them has changed in another build, the answer is the whole page without that header, and
  the router loads the address as a link does without JavaScript. It does the same with an answer that is no HTML or that comes
  from another origin after a redirect. An error page outside every layout is a whole page too. A redirect inside the site is
  followed softly.
- A script or a `<style>` of the answer runs only when it has the nonce that the policy of that answer gives, and then gets the
  one of the page on the screen. When the answer has a nonce and the page has none, the router loads the address.
- The focus stays where it is when its element does. The title of the new page goes in an `aria-live` region.
- The router keeps in the storage of the tab where each entry of the history was scrolled to, and goes there on back and forward.
  A new page is seen from its beginning or from its hash.

The layouts left out run, and nobody gets their HTML: what they give to the page through a context is there, and what they
check of the visitor is checked. A `_loading.tsx` outside one of them is not shown, for its place is not on the screen.

The answer has `cache-control: private, no-store` unless the page sets its own, and its address is not the one of the whole
page, so a cache keeps them apart.

### `_loading.tsx`

```ts
src/routes/**/_loading.tsx
```

Wraps the page of its folder, and those of the folders below, in a `Suspense` with this fallback, shown at once on
navigation. Its component gets `ctx`.

The answer begins before the `loader` ends, so its status is 200 whatever the loader does. An error after that
shows its page in the place of the fallback, with `<meta name="robots" content="noindex">` in the head. A loader that gives a
`Response` there is an error, for the answer has already begun.

### `_not-found.tsx`

```ts
src/routes/**/_not-found.tsx
```

Rendered with status 404 when `notFound()` is called below it or no route matches.

`_not-found.tsx`, `_forbidden.tsx` and `_unauthorized.tsx` get the props of an error page (`ErrorPageProps`, 042), and each
one takes the errors of its status: those of the three functions, and an `HttpError` with that status that a loader, a page, a
handler, a middleware or the parameters of the path throw. The nearest page of the status goes before any `_error.tsx`,
even one that is nearer. Without a page of the status, `_error.tsx` takes the error as any other.

What a handler or a middleware throws, and a path without a route, only have a page when the client takes HTML: its
`Accept` has `text/html` or `*/*`, or there is none. The folder of a path without a route is the one whose pattern has most
of its segments, as for a middleware (033). The layouts of the folder of the page are around it. The
`generateMetadata` of a layout is not called there when it needs a parameter of the path.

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

It gets the props of an error page and renders the whole document. It also takes the errors that no other page takes. The
file is directly in `src/routes/`, in a group or in the folder of a host.

### `_template.tsx`

```ts
src/routes/**/_template.tsx
```

Like a layout, but re-created on every navigation (fresh island state). The one of a folder goes inside its layout and
around its error page.

### `notFound`

```ts
function notFound(): never;
```

Callable in loaders, pages and server functions. It throws an `HttpError` with status 404, `forbidden` one with 403 and
`unauthorized` one with 401.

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

A layout receives each `@slot` folder beside it as a prop with that name, rendered side by side with `children`. The name of
the folder is not in the URL. The prop is the page of the slot with the address of the request, or its `_default.tsx` when no
page has it, or `null` without one.

A page of a slot has its own `loader`, which starts when the layout renders the slot. The files of the folder `@slot` that go
around pages (`_layout.tsx`, `_error.tsx`, `_loading.tsx` and the like) are around it. A `Response` from that `loader` is an
error, since the answer is of the page. The metadata of the document come from the page and its layouts.

When only a slot has an address, `children` is the `_default.tsx` beside the layout. An address of a slot that has neither
that file nor a page does not compile (`route::slot`), and neither does a slot without a `_layout.tsx` beside it. A slot has no
`.ts` files.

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
