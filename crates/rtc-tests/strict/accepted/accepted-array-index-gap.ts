// milestone: M0
// divergence: JD-006
function attempt(label: string, write: () => void): void {
  try {
    write();
    console.log(label, "no error");
  } catch (e) {
    const code = e instanceof Error && "code" in e ? String(e.code) : "none";
    console.log(label, e instanceof RangeError, code);
  }
}

function main(): void {
  const values = [1, 2, 3];
  attempt("gap", () => {
    values[5] = 6;
  });
  console.log(values.length);
  const more = [1, 2];
  attempt("length", () => {
    more.length = 4;
  });
  console.log(more.length);
}

main();
