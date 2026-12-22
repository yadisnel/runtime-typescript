// milestone: M1
// divergence: JD-006
// Every method that would leave a position without a value.
function attempt(label: string, write: () => void): void {
  try {
    write();
    console.log(label, "done");
  } catch (e) {
    console.log(label, e instanceof RangeError, e instanceof Error && "code" in e ? String(e.code) : "none");
  }
}

const values = [1, 2, 3];
attempt("next", () => {
  values[3] = 4;
});
attempt("after next", () => {
  values[5] = 6;
});
attempt("same length", () => {
  values.length = values.length;
});
attempt("longer", () => {
  values.length += 1;
});
attempt("shorter", () => {
  values.length = 1;
});
console.log(values.length);
