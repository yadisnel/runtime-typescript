import type { SitemapEntry } from "rt:http";

export default function sitemap(): SitemapEntry[] {
  return [{ url: "/" }, { url: "/posts/first" }];
}
