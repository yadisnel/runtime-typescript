# Migration report

The new project has 14 parts of the old one converted, 156 of its 175 lines. You have 4 parts to finish by hand.

## `app/actions.ts`

- Converted
  - `addNote`, an action
  - `rename`, an action

## `app/api/notes/[id]/route.ts`

- Converted
  - `GET`, to `src/routes/api/notes/[id]/index.ts`
  - `PUT`, to `src/routes/api/notes/[id]/index.ts`
- To finish by hand
  - `POST`: the body needs a type, as in `(await request.json()) as NewUser`

## `app/layout.tsx`

- Converted
  - `metadata`, with what rt gives
  - the layout, to `src/routes/_layout.tsx`

## `app/loading.tsx`

- Converted
  - the page, to `src/routes/_loading.tsx`

## `app/notes/[id]/page.tsx`

- Converted
  - `generateMetadata`, which gets `ctx`
  - the page, to `src/routes/notes/[id]/index.tsx`

## `app/page.tsx`

- Converted
  - `revalidate`, as rt says it
  - the page, to `src/routes/index.tsx`

## `components/counter.tsx`

- Converted
  - `Counter`, an island

## `components/dialog.tsx`

- To finish by hand
  - `Dialog`: it returns earlier for some value of its state, and a component of rt runs once
  - `Field`: it uses something of React or of its framework that rt does not have

## `lib/notes.ts`

- Converted
  - `LIMIT`, with what rt gives
- To finish by hand
  - `theme`: it reads the request, which only a route, a page and an action get: give it `ctx`

## `middleware.ts`

- Converted
  - the middleware, to `src/middleware.ts`
