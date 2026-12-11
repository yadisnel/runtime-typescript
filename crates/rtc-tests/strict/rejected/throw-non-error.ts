// milestone: M0
function fail(): never {
  throw "failed";
}

try {
  fail();
} catch (e) {
  console.log(String(e));
}
