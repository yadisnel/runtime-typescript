// The texts of `sitemap.ts`, `robots.ts` and `manifest.ts` (068 FR-004).
import { HashMap } from "rt:collections";
import { Timestamp } from "rt:time";
import { MANIFEST_TYPE, manifestText } from "rt:web/manifest";
import { type RobotsRules, robotsText } from "rt:web/robots";
import { type SitemapEntry, sitemapFiles } from "rt:web/sitemap";

const SITE = new URL("https://a.test");
const lines: string[] = [];

function refused(what: () => unknown): void {
  try {
    what();
    lines.push("no error");
  } catch (error) {
    lines.push(error instanceof Error ? `${error.name}: ${error.message}` : "another error");
  }
}

function sitemaps(): void {
  const pages: SitemapEntry[] = [
    { url: "/" },
    {
      url: "https://a.test/a?b=1&c='ñ'",
      lastModified: new Date(0),
      changeFrequency: "daily",
      priority: 1e-7,
      alternates: { languages: new HashMap([["es", "/es/a"]]) },
      images: ["/i.png", "https://cdn.test/j.png"],
    },
    { url: "/b", lastModified: Timestamp.fromEpochSeconds(1), priority: 0.5 },
  ];
  const show = (entries: number, bytes: number): void => {
    for (const { path, xml } of sitemapFiles(pages, SITE, { entries, bytes })) {
      lines.push(path, xml.trimEnd());
    }
  };
  show(50_000, 1_000_000);
  show(2, 1_000_000);
  lines.push(sitemapFiles(pages, SITE, { entries: 50_000, bytes: 1 }).map(({ path }) => path).join(" "));
  lines.push(`${sitemapFiles([], SITE).length}`);
  refused(() => sitemapFiles([{ url: "/", priority: 1.1 }], SITE));
  refused(() => sitemapFiles([{ url: "https://b.test/" }], SITE));
  refused(() => sitemapFiles([{ url: "mailto:a@a.test" }], SITE));
}

function robots(): void {
  const show = (rules: RobotsRules): void => {
    lines.push(robotsText(rules, SITE).trimEnd(), "--");
  };
  show({ rules: {} });
  show({
    rules: [
      { userAgent: ["GPTBot", "Google-Extended"], disallow: "/" },
      { allow: "/a/b", disallow: ["/a/", "/*.pdf$"], crawlDelay: 2 },
    ],
    sitemap: ["/sitemap.xml", "https://cdn.test/map.xml"],
  });
  refused(() => robotsText({ rules: { disallow: "/a\nAllow: /" } }, SITE));
  refused(() => robotsText({ rules: { disallow: "a" } }, SITE));
  refused(() => robotsText({ rules: { userAgent: "a b" } }, SITE));
  refused(() => robotsText({ rules: { crawlDelay: -1 } }, SITE));
}

export function run(): string {
  sitemaps();
  robots();
  const icons = [{ src: "/i.png", sizes: "192x192" }];
  lines.push(MANIFEST_TYPE, manifestText({ name: "A", short_name: "a", display: "standalone", icons }));
  return lines.join("\n");
}
