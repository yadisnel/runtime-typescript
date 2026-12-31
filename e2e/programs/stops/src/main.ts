// Stops at its `debugger` when one traces it, and else goes on.

function sum(count: i32): i32 {
  let total: i32 = 0;
  for (let i: i32 = 1; i <= count; i++) total += i;
  debugger;
  return total;
}

console.log(`the sum is ${sum(3)}`);
