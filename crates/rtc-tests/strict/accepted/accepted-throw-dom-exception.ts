// milestone: M1
function fail(): never {
  throw new DOMException("not here", "NotFoundError");
}

try {
  fail();
} catch (error) {
  console.log(error instanceof DOMException, error instanceof Error, String(error));
}
