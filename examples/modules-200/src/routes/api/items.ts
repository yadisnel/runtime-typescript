import { Store053, defaults053 } from "../../lib/m053";
import { Store082, defaults082 } from "../../lib/m082";
import { Store084, defaults084 } from "../../lib/m084";

const store053 = new Store053();
store053.add(defaults053);
const store082 = new Store082();
store082.add(defaults082);
const store084 = new Store084();
store084.add(defaults084);

export function GET(): Response {
  return Response.json({
    route: "api/items",
    items: [store053.describe(53), store082.describe(82), store084.describe(84)],
  });
}
