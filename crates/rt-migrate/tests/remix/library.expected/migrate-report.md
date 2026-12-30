# Migration report

The new project has 19 parts of the old one converted, 174 of its 185 lines. You have 3 parts to finish by hand.

## `app/components/like.tsx`

- Converted
  - `Like`, an island

## `app/components/search.tsx`

- To finish by hand
  - `Search`: it uses something of React or of its framework that rt does not have

## `app/lib/books.server.ts`

- Converted
  - the file, to `src/app/lib/books.server.ts`

## `app/root.tsx`

- Converted
  - `links`, as imports and elements
  - `meta`, as `metadata`
  - the layout, to `src/routes/_layout.tsx`

## `app/routes/_auth.login.tsx`

- Converted
  - `meta`, as `metadata`
- To finish by hand
  - `Login`: it uses something of React or of its framework that rt does not have

## `app/routes/_auth.tsx`

- Converted
  - the layout, to `src/routes/(auth)/_layout.tsx`

## `app/routes/_index.tsx`

- Converted
  - `loader`, which gives the data
  - the page, to `src/routes/index.tsx`

## `app/routes/api.books[.json].ts`

- Converted
  - `loader`, which is `GET` of `src/routes/api/books.json.ts`
  - `action`, which is `POST` of `src/routes/api/books.json.ts`

## `app/routes/books.$id.tsx`

- Converted
  - `loader`, which gives the data
  - `action`, which is `POST` of `src/routes/books/[id].tsx`
  - the page, to `src/routes/books/[id].tsx`
- To finish by hand
  - `ErrorBoundary`: write an `_error.tsx`, which gets the error and `ctx`

## `app/routes/books.tsx`

- Converted
  - `loader`, which gives the data
  - the layout, to `src/routes/books/_layout.tsx`

## `app/routes/books_.new/heading.tsx`

- Converted
  - the file, to `src/app/routes/books_.new/heading.tsx`

## `app/routes/books_.new/route.tsx`

- Converted
  - the page, to `src/routes/(books_)/books/new.tsx`

## `app/routes/files.$.ts`

- Converted
  - `loader`, which is `GET` of `src/routes/files/[...splat].ts`
