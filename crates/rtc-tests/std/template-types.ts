// Values of the template literal types: they are texts.
type Size = `${number}px`;
type Route = `/${string}`;

class Box {
  constructor(readonly width: Size) {}
  widened(by: number): Size {
    return `${Number.parseFloat(this.width) + by}px`;
  }
}

const isRoute = (text: string): text is Route => text.startsWith("/");

function first<T extends Route>(routes: readonly T[]): T | undefined {
  return routes[0];
}

export function run(): string {
  const out: string[] = [];
  const box = new Box("10px");
  out.push(box.width, box.widened(5), box.widened(5).toUpperCase(), `${box.width.length}`);
  const routes: Route[] = ["/a", "/b/c"];
  const given = ["x", "/d"].filter(isRoute);
  out.push([...routes, ...given].join(), `${first(routes)}`, `${first([])}`);
  const sizes = new Map<Size, Route>([["1px", "/one"]]);
  sizes.set(`${2}px`, "/two");
  out.push(`${sizes.get("2px")} ${sizes.has("3px")}`);
  let letters = 0;
  for (const letter of routes[1] ?? "/") {
    letters += letter === "/" ? 1 : 0;
  }
  out.push(`${letters}`);
  const either: Size | number = out.length > 2 ? "7px" : 7;
  out.push(typeof either === "string" ? either : "number");
  return out.join("\n");
}
