// What `typeof` gives is one of eight names.
function f(x: unknown): void {
  if (typeof x === "strin") {
    return;
  }
  if ("nmber" !== typeof x) {
    return;
  }
  switch (typeof x) {
    case "objct":
      break;
    case "string":
      break;
  }
  const t = typeof x;
  if (t === "foo" || t === "number") {
    return;
  }
  const u: "string" = typeof x;
  const v: string = typeof x;
  let w = typeof x;
  w = "string";
  w = "text";
}
export {};
