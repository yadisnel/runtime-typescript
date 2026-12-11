// milestone: M1
interface Prices {
  apple: number;
  pear: number;
}

function main(): void {
  const prices: Prices = { apple: 3, pear: 5 };
  console.log(Object.keys(prices).join(","));
  console.log(Object.values(prices).reduce((a, b) => a + b, 0));
  for (const [name, price] of Object.entries(prices)) {
    console.log(name, price);
  }
  const frozen = Object.freeze({ ...prices });
  console.log(Object.isFrozen(frozen), frozen.apple);
}

main();
