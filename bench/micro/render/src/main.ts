// The time to render a page with a list of 100 products. `react.mjs` renders the same one with React. It prints the
// milliseconds of each round and the page.
import { render } from "rt:ui";

import { page, type Product } from "./page.tsx";

const ROUNDS = 7;
const TIMES = 2_000;
const PRODUCTS = 100;

const products = Array.from(
  { length: PRODUCTS },
  (_, id): Product => ({
    id,
    name: `Shoes <${id}>`,
    text: "They are light, they last for years & they come in four colours",
    cents: 1_995 + id,
    isNew: id % 3 === 0,
  }),
);

const times: number[] = [];
let html = "";
while (times.length < ROUNDS) {
  const begin = performance.now();
  let left = TIMES;
  while (left > 0) {
    html = await render(page(products)).text();
    left -= 1;
  }
  times.push(performance.now() - begin);
}
console.log(JSON.stringify({ render: times, html }));
