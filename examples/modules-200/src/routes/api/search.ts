import { Store054, defaults054 } from "../../lib/m054";
import { Store115, defaults115 } from "../../lib/m115";
import { Store165, defaults165 } from "../../lib/m165";

const store054 = new Store054();
store054.add(defaults054);
const store115 = new Store115();
store115.add(defaults115);
const store165 = new Store165();
store165.add(defaults165);

export function GET(): Response {
  return Response.json({
    route: "api/search",
    items: [store054.describe(54), store115.describe(115), store165.describe(165)],
  });
}
