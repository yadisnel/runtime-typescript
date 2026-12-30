// The elements of the head that the metadata of a page make (068 FR-002).

import { escapeHtml } from "../text/html.ts";
import type {
  Alternates,
  Icon,
  MetadataImage,
  OpenGraph,
  ResolvedMetadata,
  RobotsMetadata,
  Twitter,
  Verification,
} from "./metadata.ts";
import { byName, siteUrl } from "./site_url.ts";

/** An attribute of an element; one without a value is left out. */
type Attribute = readonly [name: string, value: string | undefined];

function element(name: string, attributes: readonly Attribute[]): string {
  const written = attributes.map(([key, value]) =>
    value === undefined ? "" : ` ${key}="${escapeHtml(value)}"`);
  return `<${name}${written.join("")}>`;
}

/** The `<meta name>` of a value, or nothing without one. */
function named(name: string, content: string | undefined): string {
  return content === undefined ? "" : element("meta", [["name", name], ["content", content]]);
}

/** The same for the properties of Open Graph. */
function property(name: string, content: string | undefined): string {
  return content === undefined ? "" : element("meta", [["property", name], ["content", content]]);
}

function link(rel: string, href: string, others: readonly Attribute[] = []): string {
  return element("link", [["rel", rel], ...others, ["href", href]]);
}

/** `yes` or `no`, by a field that may say nothing. */
function chosen(given: boolean | undefined, yes: string, no: string): string[] {
  if (given === undefined) {
    return [];
  }
  return [given ? yes : no];
}

function robotsOf(robots: RobotsMetadata): string {
  const { maxSnippet, maxImagePreview, maxVideoPreview } = robots;
  return [
    ...chosen(robots.index, "index", "noindex"),
    ...chosen(robots.follow, "follow", "nofollow"),
    ...(robots.noarchive === true ? ["noarchive"] : []),
    ...(robots.nosnippet === true ? ["nosnippet"] : []),
    ...(robots.noimageindex === true ? ["noimageindex"] : []),
    ...(maxSnippet === undefined ? [] : [`max-snippet:${maxSnippet}`]),
    ...(maxImagePreview === undefined ? [] : [`max-image-preview:${maxImagePreview}`]),
    ...(maxVideoPreview === undefined ? [] : [`max-video-preview:${maxVideoPreview}`]),
  ].join(", ");
}

function alternatesOf({ canonical, languages }: Alternates, site: URL): string[] {
  const out = canonical === undefined ? [] : [link("canonical", siteUrl(canonical, site).href)];
  for (const [language, url] of byName(languages)) {
    out.push(link("alternate", siteUrl(url, site).href, [["hreflang", language]]));
  }
  return out;
}

function graphImage(image: MetadataImage, site: URL): string[] {
  const { width, height } = image;
  return [
    property("og:image", siteUrl(image.url, site).href),
    property("og:image:type", image.type),
    property("og:image:width", width === undefined ? undefined : String(width)),
    property("og:image:height", height === undefined ? undefined : String(height)),
    property("og:image:alt", image.alt),
  ];
}

function graphOf(graph: OpenGraph, page: ResolvedMetadata, site: URL): string[] {
  const { url, images = [] } = graph;
  return [
    property("og:type", graph.type ?? "website"),
    property("og:title", graph.title ?? page.title),
    property("og:description", graph.description ?? page.description),
    property("og:url", url === undefined ? undefined : siteUrl(url, site).href),
    property("og:site_name", graph.siteName),
    property("og:locale", graph.locale),
    ...images.flatMap((image) => graphImage(image, site)),
  ];
}

function twitterOf(twitter: Twitter, site: URL): string[] {
  const { images = [] } = twitter;
  return [
    // Without a card, the image is not shown.
    named("twitter:card", twitter.card ?? (images.length > 0 ? "summary_large_image" : undefined)),
    named("twitter:site", twitter.site),
    named("twitter:creator", twitter.creator),
    named("twitter:title", twitter.title),
    named("twitter:description", twitter.description),
    ...images.flatMap((image) => [
      named("twitter:image", siteUrl(image.url, site).href),
      named("twitter:image:alt", image.alt),
    ]),
  ];
}

function iconOf(icon: Icon, site: URL): string {
  const { rel = "icon", type, sizes } = icon;
  return link(rel, siteUrl(icon.url, site).href, [["type", type], ["sizes", sizes]]);
}

function verificationOf({ google, bing, yandex }: Verification): string[] {
  return [
    named("google-site-verification", google),
    named("msvalidate.01", bing),
    named("yandex-verification", yandex),
  ];
}

/** The HTML that the metadata of a page put in its head. `site` is the address of the site. */
export function metadataHead(page: ResolvedMetadata, site: URL): string {
  const { title, keywords, robots, alternates, openGraph, twitter, verification, manifest } = page;
  const { authors = [], icons = [], other } = page;
  return [
    title === undefined ? "" : `<title>${escapeHtml(title)}</title>`,
    named("description", page.description),
    named("keywords", keywords?.join(", ")),
    ...authors.flatMap(({ name, url }) => [
      named("author", name),
      url === undefined ? "" : link("author", siteUrl(url, site).href),
    ]),
    named("viewport", page.viewport),
    named("theme-color", page.themeColor),
    named("robots", robots === undefined ? undefined : robotsOf(robots)),
    ...(alternates === undefined ? [] : alternatesOf(alternates, site)),
    manifest === undefined ? "" : link("manifest", siteUrl(manifest, site).href),
    ...icons.map((icon) => iconOf(icon, site)),
    ...(openGraph === undefined ? [] : graphOf(openGraph, page, site)),
    ...(twitter === undefined ? [] : twitterOf(twitter, site)),
    ...(verification === undefined ? [] : verificationOf(verification)),
    ...byName(other).map(([name, value]) => named(name, value)),
  ].join("");
}
