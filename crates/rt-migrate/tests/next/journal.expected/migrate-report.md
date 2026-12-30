# Migration report

The new project has 17 parts of the old one converted, 202 of its 208 lines. You have 1 part to finish by hand.

## `components/card.tsx`

- Converted
  - `Card`, with what rt gives

## `components/like.tsx`

- Converted
  - `Like`, an island

## `lib/entries.ts`

- Converted
  - the file, to `src/lib/entries.ts`

## `pages/404.tsx`

- Converted
  - the page, to `src/routes/_not-found.tsx`

## `pages/_app.tsx`

- Converted
  - the layout, to `src/routes/_template.tsx`

## `pages/_document.tsx`

- Converted
  - the layout, to `src/routes/_layout.tsx`

## `pages/_error.tsx`

- To finish by hand
  - `pages/_error.tsx`: write an `_error.tsx`, which gets the error and `ctx`

## `pages/api/entries/[id].ts`

- Converted
  - the handler, which is `GET` of `src/routes/api/entries/[id].ts`

## `pages/api/entries/index.ts`

- Converted
  - the handler, which is `GET` and `POST` of `src/routes/api/entries/index.ts`

## `pages/entries/[id]/edit.tsx`

- Converted
  - `getServerSideProps`, which is the `loader` of the page
  - the page, to `src/routes/entries/[id]/edit.tsx`

## `pages/entries/[id]/index.tsx`

- Converted
  - `getStaticProps`, which is the `loader` of the page
  - `getStaticPaths`, which is `paths`
  - the page, to `src/routes/entries/[id]/index.tsx`

## `pages/index.tsx`

- Converted
  - `getStaticProps`, which is the `loader` of the page
  - the page, to `src/routes/index.tsx`

## `pages/search.tsx`

- Converted
  - `getServerSideProps`, which is the `loader` of the page
  - the page, to `src/routes/search.tsx`
