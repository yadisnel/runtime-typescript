// @threw: varies random bytes
// A build of the same sources gives the same program, and no `catch` hides that it would not.
import { random } from "rt:crypto";
export const id = comptime(() => { try { return random.uuid(); } catch { return ""; } });
