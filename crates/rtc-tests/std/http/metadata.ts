// The metadata of a route, from its layouts to its page, and the head that they make (068 FR-002, FR-006).
import { HashMap } from "rt:collections";
import { jsonLdText } from "rt:web/json_ld";
import { mergedMetadata, type Metadata, type ResolvedMetadata } from "rt:web/metadata";
import { metadataHead } from "rt:web/metadata_head";

const SITE = new URL("https://shop.test/base");
const lines: string[] = [];

/** The metadata of a route, from its first layout to its page. */
function resolvedMetadata(all: readonly Metadata[]): ResolvedMetadata {
  return all.reduce<ResolvedMetadata>((outer, own) => mergedMetadata(outer, own), {});
}

const ROOT: Metadata = {
  title: { default: "Shop", template: "%s | Shop" },
  description: "Things",
  viewport: "width=device-width",
  openGraph: { siteName: "Shop", images: [{ url: "/og.png", width: 1200, height: 630, alt: "a \"shop\"" }] },
  twitter: { card: "summary", site: "@shop" },
};

function show(name: string, ...all: Metadata[]): void {
  const head = metadataHead(resolvedMetadata(all), SITE);
  lines.push(name, ...head.replaceAll("><", ">\n<").split("\n").map((line) => `  ${line}`));
}

function titles(): void {
  const title = (...all: Metadata[]): string => resolvedMetadata(all).title ?? "none";
  lines.push(title());
  lines.push(title(ROOT));
  lines.push(title(ROOT, { title: "Cart" }));
  lines.push(title(ROOT, { title: "$& %s" }));
  lines.push(title(ROOT, {}, { title: "Deep" }));
  lines.push(title(ROOT, { title: { default: "Blog", template: "%s - Blog" } }));
  lines.push(title(ROOT, { title: { default: "Blog", template: "%s - Blog" } }, { title: "Post" }));
  lines.push(title(ROOT, { description: "no title" }));
}

function refused(url: string): string {
  try {
    metadataHead(resolvedMetadata([{ alternates: { canonical: url } }]), SITE);
    return "no error";
  } catch (error) {
    return error instanceof Error ? `${error.name}: ${error.message}` : "another error";
  }
}

export function run(): string {
  titles();
  show("page", ROOT, {
    title: "A <b> & \"c\"",
    openGraph: { type: "article", url: "/a?b=c&d" },
    twitter: { card: "summary_large_image", images: [{ url: "https://cdn.test/t.png", alt: "t" }] },
    alternates: {
      canonical: "/a",
      languages: new HashMap([["es", "/es/a"], ["x-default", "/a"]]),
    },
  });
  show("all", {
    keywords: ["one", "two"],
    authors: [{ name: "Ada" }, { name: "Alan", url: "https://alan.test/" }],
    robots: {
      index: false,
      follow: true,
      noarchive: true,
      nosnippet: false,
      maxSnippet: -1,
      maxImagePreview: "large",
      maxVideoPreview: 5,
    },
    icons: [{ url: "/icon.svg", type: "image/svg+xml" }, { url: "/apple.png", rel: "apple-touch-icon", sizes: "180x180" }],
    manifest: "/manifest.webmanifest",
    themeColor: "#fff",
    verification: { google: "g", bing: "b", yandex: "y" },
    other: new HashMap([["rating", "general"]]),
  });
  lines.push(refused("javascript:alert(1)"));
  lines.push(jsonLdText({ "@type": "Article", headline: "</script><!-- & \u2028" }));
  return lines.join("\n");
}
