// Says to the servers of the program that the file of `SOURCE` has changed.
import { revalidateTag } from "rt:cache";

import { TAG } from "../src/data.server.ts";

await revalidateTag(TAG);
