// The page of `src/page.tsx` with React, written without JSX so that Node runs it as it is.
import { createElement as h } from "react";
import { renderToReadableStream } from "react-dom/server.edge";

const ROUNDS = 7;
const TIMES = 2_000;
const PRODUCTS = 100;

const products = Array.from({ length: PRODUCTS }, (_, id) => ({
  id,
  name: `Shoes <${id}>`,
  text: "They are light, they last for years & they come in four colours",
  cents: 1_995 + id,
  isNew: id % 3 === 0,
}));

function Item({ product }) {
  const address = `/products/${product.id}`;
  const image = { src: `${address}.webp`, alt: product.name, width: "320", height: "240", loading: "lazy" };
  return h(
    "li",
    { className: product.isNew ? "product new" : "product" },
    h("a", { href: address }, h("img", image), h("h2", null, product.name)),
    h("p", null, product.text),
    h("strong", null, (product.cents / 100).toFixed(2), " €"),
  );
}

function Page({ products }) {
  const items = products.map((product) => h(Item, { key: product.id, product }));
  const main = h("main", null, h("h1", null, "Shoes"), h("ul", null, items));
  return h("html", { lang: "en" }, h("head", null, h("title", null, "Shoes")), h("body", null, main));
}

const times = [];
let html = "";
while (times.length < ROUNDS) {
  const begin = performance.now();
  for (let left = TIMES; left > 0; left -= 1) {
    html = await new Response(await renderToReadableStream(h(Page, { products }))).text();
  }
  times.push(performance.now() - begin);
}
console.log(JSON.stringify({ render: times, html }));
