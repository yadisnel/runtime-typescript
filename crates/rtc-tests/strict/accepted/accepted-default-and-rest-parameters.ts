// milestone: M0
function greet(name: string, greeting: string = "hello"): string {
  return `${greeting}, ${name}`;
}

function total(label: string, ...values: number[]): string {
  return `${label}=${values.reduce((a, b) => a + b, 0)} (${values.length})`;
}

function main(): void {
  console.log(greet("ada"));
  console.log(greet("ada", "hi"));
  console.log(total("none"));
  console.log(total("some", 1, 2, 3));
  const numbers = [4, 5, 6];
  console.log(total("spread", ...numbers));
}

main();
