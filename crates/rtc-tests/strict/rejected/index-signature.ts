// milestone: M0
interface Prices {
  [product: string]: number;
}

function total(prices: Prices): number {
  return Object.values(prices).reduce((sum, price) => sum + price, 0);
}

console.log(total({ apple: 2, pear: 3 }));
