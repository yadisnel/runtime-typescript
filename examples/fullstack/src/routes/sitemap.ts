import type { SitemapEntry } from "rt:http";

/** The pages that anybody reads. */
export default function sitemap(): Promise<SitemapEntry[]> {
  return Promise.resolve([{ url: "/" }, { url: "/sign-in" }, { url: "/sign-up" }]);
}
