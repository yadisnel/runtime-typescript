// What seals the cookies that the library itself leaves in a browser: the page of a form (044) and the draft mode (066).
import type { Bytes } from "../bytes/bytes.ts";
import { get as variable } from "../config/env.ts";
import { run } from "../crypto/call.ts";
import { PROCESS_KEY } from "../crypto/native.ts";
import { Sealer } from "./sealed.ts";

/** The secret of the replicas of a program, any of which may get the next request. */
const SECRET = "RT_SECRET";

/** Without a secret of its own, a program has one until it ends, the same for all its cores. */
export function programSealer(use: string): () => Sealer {
  let known: Sealer | undefined;
  return () => {
    if (known === undefined) {
      const secret: string | Bytes = variable(SECRET) ?? run(PROCESS_KEY, [], []);
      known = new Sealer([secret], use);
    }
    return known;
  };
}
