import type { SitemapEntry } from "rt:http";

export default async function sitemap(): Promise<SitemapEntry[]> {
  return [{ url: "/" }, { url: "/books/1" }];
}
