// @threw: network
// A build has no network.
import { dns } from "rt:net";
export const asked = comptime(() => { dns.lookup("example.com").catch(() => {}); return 1; });
