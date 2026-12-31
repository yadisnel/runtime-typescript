// The locale of a visitor: RFC 4647 lookup over `Accept-Language`.

const ANY = "*";
/** The most ranges that are read of a header: a browser sends fewer, and each one has its cost. */
const MOST_RANGES = 64;
const WEIGHT = /^q=(0(?:\.\d{0,3})?|1(?:\.0{0,3})?)$/i;

/** The ranges of the header, the one with the greatest weight first; those with the same one stay in their order. */
export function rangesOf(header: string): string[] {
  const ranges: { range: string; weight: number }[] = [];
  for (const item of header.split(",", MOST_RANGES)) {
    const [range = "", ...parameters] = item.split(";").map((part) => part.trim());
    const given = parameters
      .map((parameter) => WEIGHT.exec(parameter)?.[1])
      .find((one) => one !== undefined);
    // A weight that is not one leaves the range out.
    const weight = parameters.length === 0 ? 1 : Number(given ?? "0");
    if (range !== "" && weight > 0) {
      ranges.push({ range: range.toLowerCase(), weight });
    }
  }
  return ranges.sort((a, b) => b.weight - a.weight).map(({ range }) => range);
}

/** `range` without its last subtag, and without the one letter that would be left at the end. */
function shorter(range: string): string {
  const end = range.lastIndexOf("-");
  if (end < 0) {
    return "";
  }
  const rest = range.slice(0, end);
  const last = rest.lastIndexOf("-");
  return last >= 0 && rest.length - last === 2 ? rest.slice(0, last) : rest;
}

/** The one of `available` that `range` finds by lookup. */
export function lookup(range: string, available: readonly string[]): string | undefined {
  let left = range.toLowerCase();
  while (left !== "") {
    const wanted = left;
    const found = available.find((one) => one.toLowerCase() === wanted);
    if (found !== undefined) {
      return found;
    }
    left = shorter(left);
  }
  return undefined;
}

/**
 * The best of the languages you have for an `Accept-Language` header.
 * @example
 * ```ts
 * console.log(negotiate("es-ES,es;q=0.9,en;q=0.5", ["en", "es"], "en")); // es
 * ```
 */
export function negotiate(
  acceptLanguage: string,
  available: readonly string[],
  fallback: string,
): string {
  for (const range of rangesOf(acceptLanguage)) {
    // `*` says nothing of which one, as RFC 4647 leaves it.
    const found = range === ANY ? undefined : lookup(range, available);
    if (found !== undefined) {
      return found;
    }
  }
  return fallback;
}
