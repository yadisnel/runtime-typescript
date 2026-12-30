// The pages of Markdown and MDX that `/sitemap.xml` has besides what the function of `sitemap.ts` gives (069 FR-005).
// @std: web/context, http/site_files
import { Ctx } from "rt:http";
import { sitemap, type TextPage } from "rt:http/site_files";

const PAGES: readonly TextPage[] = [
  { path: "/given" },
  { path: "/whole" },
  { path: "/titled", metadata: { title: "Titled" } },
  { path: "/listed", metadata: { robots: { index: true } } },
  { path: "/hidden", metadata: { robots: { index: false } } },
];

export async function run(): Promise<string> {
  const handler = sitemap(() => [{ url: "/given" }, { url: "https://a.example/whole" }], PAGES);
  const response = await handler(Ctx.of(new Request("https://a.example/sitemap.xml"), {}));
  const text = await response.text();
  return [...text.matchAll(/<loc>([^<]*)<\/loc>/g)].map(([, address]) => address ?? "").join("\n");
}
