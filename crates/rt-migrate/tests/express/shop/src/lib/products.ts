export interface Product {
  id: string;
  name: string;
  price: number;
}

export interface NewProduct {
  name: string;
  price: number;
}

const products = new Map<string, Product>([["1", { id: "1", name: "pen", price: 2 }]]);

export async function all(word?: string): Promise<Product[]> {
  return [...products.values()].filter(({ name }) => name.includes(word ?? ""));
}

export async function find(id: string): Promise<Product | undefined> {
  return products.get(id);
}

export async function add({ name, price }: NewProduct): Promise<Product> {
  const product = { id: String(products.size + 1), name, price };
  products.set(product.id, product);
  return product;
}

export async function drop(id: string): Promise<boolean> {
  return products.delete(id);
}
