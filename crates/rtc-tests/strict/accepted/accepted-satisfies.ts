// milestone: M0
interface Route {
  path: string;
  methods: readonly string[];
}

const routes = {
  home: { path: "/", methods: ["GET"] },
  items: { path: "/items", methods: ["GET", "POST"] },
} satisfies Record<string, Route>;

function main(): void {
  console.log(routes.home.path, routes.items.methods.length);
  const home: Route = routes.home;
  console.log(home.methods.join(","));
}

main();
