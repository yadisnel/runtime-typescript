// milestone: M0
interface User {
  name: string;
  age: number;
  address: { city: string; zip: string };
}

function main(): void {
  const user: User = { name: "ada", age: 36, address: { city: "london", zip: "n1" } };
  const { name, address: { city }, ...rest } = user;
  console.log(name, city, rest.age);
  const [first, second = 0, ...others] = [10, 20, 30, 40];
  console.log(first, second, others.join("+"));
  let a = 1;
  let b = 2;
  [a, b] = [b, a];
  console.log(a, b);
  const pairs: [string, number][] = [["x", 1], ["y", 2]];
  for (const [key, value] of pairs) {
    console.log(key, value);
  }
}

main();
