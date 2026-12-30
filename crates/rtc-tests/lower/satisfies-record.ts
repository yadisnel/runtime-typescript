// `satisfies` checks a literal and leaves it its own type: the names of its properties, and the tuples and the texts that
// the type asks for.
interface Route {
  path: string;
  methods: readonly string[];
}

const routes = {
  home: { path: "/", methods: ["GET"] },
  items: { path: "/items", methods: ["GET", "POST"] },
} satisfies Record<string, Route>;

const sizes = { small: [1, 2], large: [3, 4] } satisfies Record<string, [number, number]>;

const steps = [{ name: "a", next: "b" }, { name: "b" }] satisfies { name: string; next?: string }[];

function count(route: Route): number {
  return route.methods.length;
}

export function run(): string {
  const home: Route = routes.home;
  let out = `${routes.home.path} ${home.methods[0]} ${count(routes.items)}`;
  routes.items.methods.push("PUT");
  const [width, height] = sizes.large;
  out += `;${count(routes.items)} ${width * height} ${sizes.small[1]}`;
  const inner = { on: { run: (n: number) => n + 1 } } satisfies { on: { run: (n: number) => number } };
  out += `;${inner.on.run(4)} ${steps.length} ${steps[1]?.name}`;
  return out;
}
