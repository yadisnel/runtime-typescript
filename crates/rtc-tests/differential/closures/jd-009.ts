// divergence: JD-009
// `arguments` is no name.

function count(): number {
  return arguments.length;
}
console.log(count());
