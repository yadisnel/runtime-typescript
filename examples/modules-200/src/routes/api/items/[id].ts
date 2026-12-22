import { Store046, defaults046 } from "../../../lib/m046";
import { Store051, defaults051 } from "../../../lib/m051";
import { Store124, defaults124 } from "../../../lib/m124";

const store046 = new Store046();
store046.add(defaults046);
const store051 = new Store051();
store051.add(defaults051);
const store124 = new Store124();
store124.add(defaults124);

export function GET(): Response {
  return Response.json({
    route: "api/items/[id]",
    items: [store046.describe(46), store051.describe(51), store124.describe(124)],
  });
}
