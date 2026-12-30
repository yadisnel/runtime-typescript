// divergence: JD-004
// `throw` takes an `Error`.

try {
  throw "text";
} catch {
  console.log("caught");
}
