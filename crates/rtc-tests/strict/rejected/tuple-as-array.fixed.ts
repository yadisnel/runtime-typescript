// milestone: M0
function sum(numbers: readonly number[]): number {
  return numbers.reduce((total, one) => total + one, 0);
}

const pair: [number, number] = [1, 2];
console.log(sum(pair));
