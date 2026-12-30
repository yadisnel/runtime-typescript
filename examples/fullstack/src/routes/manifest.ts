import type { WebAppManifest } from "rt:http";

export default function manifest(): WebAppManifest {
  return { name: "Tasks and talk", short_name: "Tasks", start_url: "/", display: "standalone" };
}
