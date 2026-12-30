// What the router answers with for `sitemap.ts`, `robots.ts` and `manifest.ts`: the types, the parts of a long sitemap and
// how many times each function is called (068 FR-004).
// @std: web/context, web/router, http/site_files
import { Ctx, HttpError, type SitemapEntry } from "rt:http";
import { find, type Place } from "rt:web/router";
import { manifest, robots, sitemap } from "rt:http/site_files";

type Handler = (ctx: Ctx) => Promise<Response>;

async function shown(handler: Handler, address: string): Promise<string> {
  try {
    const response = await handler(Ctx.of(new Request(address), {}));
    const kept = response.headers.get("cache-control") ?? "none";
    const text = await response.text();
    const start = text.slice(0, 160).trimEnd();
    return `${response.headers.get("content-type") ?? "none"}; ${kept}; ${text.length}\n${start}`;
  } catch (error) {
    return error instanceof HttpError ? `${error.status}` : "another error";
  }
}

function parts(): string {
  const leaf = (route: number): Place => ({
    route,
    fixed: [],
    after: [],
    parameter: -1,
    rest: -1,
    scope: -1,
  });
  const names = ["sitemap-*.xml", "sitemap-9.xml"];
  const root: Place = { route: -1, fixed: names, after: [1, 2], parameter: 3, rest: -1, scope: -1 };
  const tree = [root, leaf(1), leaf(2), leaf(3)];
  const asked = ["sitemap-1.xml", "sitemap-12.xml", "sitemap-9.xml", "sitemap-.xml", "sitemap-a.xml", "sitemap-1"];
  return asked.map((name) => `${name} ${find(tree, [name])?.route ?? -1}`).join(", ");
}

export async function run(): Promise<string> {
  const calls: string[] = [];
  const few = sitemap(async () => {
    calls.push("few");
    return [{ url: "/" }];
  });
  const many = sitemap(() => {
    calls.push("many");
    return Array.from({ length: 50_001 }, (_, place): SitemapEntry => ({ url: `/${place}` }));
  });
  const rules = robots(() => {
    calls.push("robots");
    return { rules: { disallow: "/admin" }, sitemap: "/sitemap.xml" };
  });
  const app = manifest(() => {
    calls.push("manifest");
    return { name: "A", start_url: "/" };
  });
  const lines = [
    await shown(few, "https://a.example/sitemap.xml"),
    await shown(few, "https://a.example/sitemap.xml?again"),
    await shown(few, "https://b.example/sitemap.xml"),
    await shown(few, "https://a.example/sitemap-1.xml"),
    await shown(many, "https://a.example/sitemap.xml"),
    await shown(many, "https://a.example/sitemap-2.xml"),
    await shown(many, "https://a.example/sitemap-3.xml"),
    await shown(rules, "https://a.example/robots.txt"),
    await shown(app, "https://a.example/manifest.webmanifest"),
    await shown(app, "https://b.example/manifest.webmanifest"),
    calls.join(" "),
    parts(),
  ];
  return lines.join("\n");
}
