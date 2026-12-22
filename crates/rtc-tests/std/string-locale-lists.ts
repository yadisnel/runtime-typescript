// Every tag of a list of locales is checked, as ECMA-402 says in `CanonicalizeLocaleList`. Node 24 only checks the
// first one here, so the output of this program is the one of the standard.

export function run(): string {
  try {
    return "a".toLocaleUpperCase(["es", "x"]);
  } catch (error) {
    return error instanceof RangeError ? `${error.name} ${error.code ?? ""}` : "another";
  }
}
