// milestone: M0
function fail(): never {
  throw new Error("failed");
}

try {
  fail();
} catch (e) {
  console.log(e instanceof Error ? e.message : "other");
}
