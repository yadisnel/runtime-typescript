// milestone: M0
import { HashMap } from "rt:collections";

function total(prices: HashMap<string, number>): number {
  let sum = 0;
  for (const price of prices.values()) {
    sum += price;
  }
  return sum;
}

console.log(total(new HashMap([["apple", 2], ["pear", 3]])));
