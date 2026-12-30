// A type guard tells that an `unknown` has a `decimal`, which is an object of its class (048 FR-002).
import { decimal } from "rt:num";

interface Priced {
  name: string;
  price: decimal;
}

function isPriced(value: unknown): value is Priced {
  return typeof value === "object" && value !== null && "price" in value && value.price instanceof decimal;
}

function shown(value: unknown): string {
  return isPriced(value) ? `${value.name} costs ${value.price.toString()}` : "no price";
}

const cheap: Priced = { name: "pen", price: decimal.from("1.50") };

export function run(): string {
  return [shown(cheap), shown({ name: "pen", price: 1.5 }), shown("pen"), shown(null)].join("\n");
}
