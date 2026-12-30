import type { WebAppManifest } from "rt:http";

export default function manifest(): WebAppManifest {
  return { name: "Shop", start_url: "/" };
}
