// @http
// @setting: http.client.allow=127.0.0.0/8
// @setting: cache.cdn_purge=http://127.0.0.1:8080/refuses
// @std: cache/tags
// What the CDN hears of each tag that changes. This one refuses all, and its answer says what it was asked.
import { revalidatePath } from "rt:cache";
import "rt:cache/purge";
import { elsewhere } from "rt:cache/tags";
import { HttpClientError } from "rt:http";

/** More than the connections that a client has with a server: each purge gives its own back, also after a long answer. */
const MANY = 100;

/** What the CDN is asked for `tag`. */
async function asked(tag: string): Promise<string> {
  try {
    for (const tell of elsewhere) {
      await tell(tag, 0);
    }
    return "nothing";
  } catch (error) {
    return error instanceof HttpClientError ? `${error.status} ${error.body}` : `${error}`;
  }
}

export async function run(): Promise<string> {
  const lines = [await asked("books"), await asked("a \"b\" ñ")];
  // A path is no tag of the CDN.
  const told = elsewhere.length;
  const heard: string[] = [];
  elsewhere.push(async (tag) => {
    heard.push(tag);
  });
  await revalidatePath("/blog");
  const [path = ""] = heard;
  elsewhere.pop();
  lines.push(`${told} ${await asked(path)}`);
  let refused = 0;
  while (refused < MANY && (await asked(`long-${refused}`)).startsWith("400 ")) {
    refused += 1;
  }
  lines.push(`${refused} of ${MANY}`);
  return lines.join("\n");
}
