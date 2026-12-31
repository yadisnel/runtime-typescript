// milestone: M1
interface Priced {
  price: number;
  valueOf(): unknown;
}

const apple: Priced = { price: 2 };

console.log(apple.valueOf());
console.log(apple.hasOwnProperty("price"));
