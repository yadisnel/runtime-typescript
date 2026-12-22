import { Store027, defaults027 } from "../../lib/m027";
import { Store037, defaults037 } from "../../lib/m037";
import { Store081, defaults081 } from "../../lib/m081";

const store027 = new Store027();
store027.add(defaults027);
const store037 = new Store037();
store037.add(defaults037);
const store081 = new Store081();
store081.add(defaults081);

export function GET(): Response {
  return Response.json({
    route: "api/health",
    items: [store027.describe(27), store037.describe(37), store081.describe(81)],
  });
}
