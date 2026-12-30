// The CDN in front of the program (066 FR-008): `[cache] cdn_purge` has the URL that hears each tag that changes.
// @internal

import { httpClient } from "../http/client/client.ts";
import { programSetting } from "./native.ts";
import { elsewhere } from "./tags.ts";

const client = httpClient();

elsewhere.push(async (tag) => {
  await client.post(programSetting("cache.cdn_purge"), { json: { tags: [tag] } });
});
