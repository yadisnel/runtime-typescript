// The structured data of a page cannot end its script (068 FR-006).
// @filename: main.ts
import { renderToString } from "rt:ui";
import { ArticlePage, Shop } from "./page.tsx";

export async function run(): Promise<string> {
  return [
    await renderToString(ArticlePage({ headline: "</script><script>alert(1)</script><!-- & \u2028\u2029" })),
    await renderToString(Shop({ name: "Cup \"big\"", price: 9.5 })),
  ].join("\n");
}
// @filename: page.tsx
import { type JSX, jsonLd } from "rt:ui";

export function ArticlePage(props: { headline: string }): JSX.Element {
  return (
    <article>
      {jsonLd({
        "@context": "https://schema.org",
        "@type": "Article",
        headline: props.headline,
        datePublished: "2026-12-30",
        author: [{ "@type": "Person", name: "Ada" }, { "@type": "Organization", name: "A & B" }],
      })}
      <h1>{props.headline}</h1>
    </article>
  );
}

export function Shop(props: { name: string; price: number }): JSX.Element {
  return jsonLd({
    "@context": "https://schema.org",
    "@type": "Product",
    name: props.name,
    offers: {
      "@type": "Offer",
      price: props.price,
      priceCurrency: "EUR",
      availability: "https://schema.org/InStock",
    },
  });
}
