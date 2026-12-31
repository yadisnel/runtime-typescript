# Pages for search engines

A page says what it is in the `metadata` that it exports, and `src/routes/_layout.tsx` has what all of them share:

```tsx
// src/routes/_layout.tsx
export const metadata: Metadata = {
  title: { default: "Shop", template: "%s | Shop" },
};
// src/routes/shoes.tsx
export const metadata: Metadata = {
  title: "Shoes",
  description: "Shoes for the city and for the mountain.",
  alternates: { canonical: "/shoes" },
};
```

`/shoes` has the title `Shoes | Shop`. When the metadata depend on the request or on the data, export `generateMetadata`
in their place. [The reference](../contracts/api-metadata.md) has all the fields, and also `sitemap.ts`, `robots.ts` and
`jsonLd`.

## One canonical URL for each page

When several addresses show the same page, `alternates.canonical` tells a search engine which one to keep. If two
different pages have the same one, only one of them comes out in the results. To find them, run:

```sh
rt check --seo
```

```text
warning[route::same-canonical]: the pages `/bags` and `/shoes` have the same canonical URL, `/shoes`
```

The usual causes are a page that began as a copy of another, and a `canonical` in a layout, which every page inside it
takes. Give each page its own, and leave it out of the layouts.

The command does the same as `rt check`, so it ends with 0 when there are only warnings. In continuous integration, add
`--deny-warnings` for it to end with 1. If your pages mix paths and whole URLs, set `build.site` in `rt.toml` to the address
of the site, so that both can be compared. A URL that `generateMetadata` makes from the request is not compared.
