// The scripts of other sites and the data for search engines (068 FR-006, FR-007).
// @filename: main.ts
import { renderToString } from "rt:ui";
import { pages, wrong } from "./page.tsx";

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const page of pages()) {
    lines.push(await renderToString(page));
  }
  return [...lines, ...wrong()].join("\n");
}
// @filename: page.tsx
import { type JSX, jsonLd, Script, type ScriptProps } from "rt:ui";

const HASH = "sha384-oqVuAfXRKap7fdgcCY5uykM6+R9GqQ8K/uxy9rx7HNQlGYl1kPzQho1wx4JwY8wC";

export function pages(): JSX.Element[] {
  return [
    <Script src="https://a.example/a.js?b&c" />,
    <Script src="/a.js" integrity={HASH} strategy="lazyOnload" />,
    <Script strategy="idle">{"start(\"</script><SCRIPT>\")"}</Script>,
    <Script>{"window.queue = [];"}</Script>,
    <html>
      <head><meta charset="utf-8" /></head>
      <body><Script src="/first.js" strategy="beforeInteractive" /><p>Text</p></body>
    </html>,
    jsonLd({
      "@context": "https://schema.org",
      "@type": "Product",
      name: "Chair </script>",
      offers: { "@type": "Offer", price: 12.5, priceCurrency: "EUR" },
    }),
    jsonLd({
      "@context": "https://schema.org",
      "@graph": [
        { "@type": "Organization", "@id": "/#us", name: "Us" },
        { "@type": "Article", headline: "News", author: { "@id": "/#us" }, datePublished: new Date(0) },
      ],
    }),
  ];
}

export function wrong(): string[] {
  const all: ScriptProps[] = [
    {},
    { src: "/a.js", children: "a()" },
    { children: "a()", integrity: HASH },
    { src: "/a.js", integrity: "sha1-abc" },
  ];
  return all.map((props) => {
    try {
      Script(props);
      return "none";
    } catch (error) {
      return error instanceof TypeError ? error.message : "another error";
    }
  });
}
