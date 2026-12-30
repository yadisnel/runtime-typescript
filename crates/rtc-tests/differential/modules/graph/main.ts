// The order in which modules run, a cycle, exports that change, names given again and a namespace.
import Step, { count, up } from "./counter.ts";
import * as counter from "./counter.ts";
import { isEven } from "./even.ts";
import { order } from "./log.ts";
import { circle, names, square } from "./shapes/index.ts";

console.log(order.join());
up();
up();
console.log(count, counter.count, new Step(3).by, counter.default === Step);
console.log(isEven(10), isEven(7), circle(2), square(3), names.first, names.second);
