// The addresses of a site under `routing.base_path` in its metadata, its sitemap and its `robots.txt`: a path of the
// program gets it, and the file of an asset has it already.
// @setting: routing.base_path=/app
// @std: http/site_files, ui/page, web/context, web/metadata, web/metadata_head, web/robots, web/sitemap
import { Ctx } from "rt:http";
import { sitemap } from "rt:http/site_files";
import { pictured } from "rt:ui/page";
import { mergedMetadata } from "rt:web/metadata";
import { metadataHead } from "rt:web/metadata_head";
import { robotsText } from "rt:web/robots";
import { sitemapFiles } from "rt:web/sitemap";

const SITE = new URL("https://a.example");

function places(xml: string): string {
  return [...xml.matchAll(/<loc>([^<]*)<\/loc>/g)].map(([, place = ""]) => place).join(" ");
}

export async function run(): Promise<string> {
  const head = metadataHead({
    alternates: { canonical: "/news" },
    icons: [{ url: "/app/_a/icon.1.svg" }],
    openGraph: { url: "https://a.example/app/news", images: [{ url: "https://b.example/c.png" }] },
  }, SITE);
  const drawn = pictured("/posts/:slug/opengraph-image.png", ["a b"]);
  const picture = metadataHead(mergedMetadata({}, drawn), SITE);
  // A page that the function gives with its whole URL is not there twice.
  const pages = sitemap(
    () => [{ url: "/" }, { url: "https://a.example/app/notes" }],
    [{ path: "/notes" }, { path: "/post" }],
  );
  const answer = await pages(Ctx.of(new Request("https://a.example/sitemap.xml"), {}));
  const [index] = sitemapFiles([{ url: "/a" }, { url: "/b" }], SITE, { entries: 1, bytes: 10_000 });
  return [
    head,
    picture,
    places(await answer.text()),
    places(index?.xml ?? ""),
    robotsText({ rules: { disallow: "/app/admin" }, sitemap: "/sitemap.xml" }, SITE).trimEnd(),
  ].join("\n");
}
