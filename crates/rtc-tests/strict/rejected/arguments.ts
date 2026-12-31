// milestone: M0
function count(): number {
  return arguments.length;
}

console.log(count());
console.log(count.caller);
