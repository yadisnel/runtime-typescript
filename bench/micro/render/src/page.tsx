import type { JSX } from "rt:ui";

export interface Product {
  readonly id: number;
  readonly name: string;
  readonly text: string;
  readonly cents: number;
  readonly isNew: boolean;
}

const CENTS = 100;
const DECIMALS = 2;

function Item({ product }: { product: Product }): JSX.Element {
  const address = `/products/${product.id}`;
  return (
    <li class={product.isNew ? "product new" : "product"}>
      <a href={address}>
        <img src={`${address}.webp`} alt={product.name} width="320" height="240" loading="lazy" />
        <h2>{product.name}</h2>
      </a>
      <p>{product.text}</p>
      <strong>{(product.cents / CENTS).toFixed(DECIMALS)} €</strong>
    </li>
  );
}

function Page({ products }: { products: readonly Product[] }): JSX.Element {
  return (
    <html lang="en">
      <head><title>Shoes</title></head>
      <body>
        <main><h1>Shoes</h1><ul>{products.map((product) => <Item product={product} />)}</ul></main>
      </body>
    </html>
  );
}

export function page(products: readonly Product[]): JSX.Element {
  return <Page products={products} />;
}
