// The CDN in front of the program: `[cache] cdn_purge` has the URL that hears each tag that changes.
// @internal

import { httpClient } from "../http/client/client.ts";
import { HttpClientError } from "../http/client/errors.ts";
import { i32 } from "../num/convert.ts";
import { programSetting } from "./native.ts";
import { elsewhere, isPath } from "./tags.ts";

const client = httpClient();

elsewhere.push(async (tag) => {
  if (isPath(tag)) {
    return;
  }
  const answer = await client.post(programSetting("cache.cdn_purge"), { json: { tags: [tag] } });
  const text = await answer.text();
  if (!answer.ok) {
    throw new HttpClientError(i32(answer.status), answer.url, text);
  }
});
