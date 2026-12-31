+++
severity = "warning"
summary = "Several pages have the same canonical URL."
help = "Give each page its own address in `alternates.canonical`, or take it out of the layout that the pages share."
+++

`rt check --seo` finds it. A search engine takes the pages with the same canonical URL as copies of one page, keeps one and leaves
the others out of its results. It happens when a page starts as a copy of another, and when a layout has a `canonical`,
which is then the one of every page inside it.

When the pages do show the same, the warning is right and there is one page too many: leave one and redirect the others to it.

```ts
// src/routes/shoes.tsx
export const metadata: Metadata = { alternates: { canonical: "/shoes" } };
// src/routes/bags.tsx
export const metadata: Metadata = { alternates: { canonical: "/bags" } };
```
