// Results of the types of the library: `decimal` and the collections that find their keys by value.
import { HashMap } from "rt:collections";
import { decimal } from "rt:num";

const price = comptime(() => decimal.parse("-12.50"));
const prices = comptime(() => new HashMap<string, decimal>([["a", decimal.parse("0.1")], ["b", decimal.parse("-9999999999999999999999999999")]]));

export function run(): string {
  return `${price} ${price.add(decimal.parse("0.25"))} ${prices.get("a")} ${prices.get("b")} ${prices.get("c")}`;
}
