// The addresses of the routes in an island (067 FR-005): `std/ui/href.ts` has the types and says why one is refused.

type Value = string | number | bigint;

function segment(name: string, value: Value | undefined): string {
  const text = String(value ?? "");
  if (text === "" || text === "." || text === "..") {
    throw new TypeError(`The parameter '${name}' is '${text}', which is no segment of a path`);
  }
  return encodeURIComponent(text);
}

export function href(
  pattern: string,
  params: Readonly<Record<string, Value | readonly Value[]>>,
  query: Iterable<[string, Value]> = [],
): string {
  const segments = pattern.split("/").map((part) => {
      if (!part.startsWith(":") && !part.startsWith("*")) {
        return part;
      }
      const name = part.slice(1);
      const given = params[name];
      // An empty list has no segment, which is refused as an empty one.
      const all = Array.isArray(given) && given.length > 0 ? given : [given];
      return all.map((one) => segment(name, one as Value | undefined)).join("/");
    });
  const search = new URLSearchParams([...query].map(([name, value]) => [name, String(value)]));
  search.sort();
  const text = search.toString();
  return segments.join("/") + (text === "" ? "" : `?${text}`);
}
