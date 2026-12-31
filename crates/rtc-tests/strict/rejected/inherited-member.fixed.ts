// milestone: M1
interface Priced {
  price: number;
  valueOf(): unknown;
}

const apple: Priced = { price: 2, valueOf: () => 2 };

console.log(apple.valueOf());
console.log(Object.hasOwn(apple, "price"), Object.prototype.hasOwnProperty.call(apple, "price"));
