import type { RobotsRules } from "rt:http";

export default function robots(): RobotsRules {
  return { rules: { disallow: ["/chat", "/tasks"] }, sitemap: "/sitemap.xml" };
}
