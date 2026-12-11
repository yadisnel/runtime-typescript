// milestone: M1
interface User {
  id: number;
  name: string;
  email: string;
}

type Draft = Partial<User>;
type Public = Pick<User, "id" | "name">;
type WithoutEmail = Omit<User, "email">;
type Frozen = Readonly<User>;
type Full = Required<Draft>;
type Roles = Record<"admin" | "guest", boolean>;
type Getters<T> = { [K in keyof T as `get${Capitalize<string & K>}`]: () => T[K] };
type ElementOf<T> = T extends readonly (infer E)[] ? E : never;

function make(id: number): User {
  return { id, name: `user${id}`, email: `u${id}@example.com` };
}

async function load(): Promise<number> {
  return 7;
}

function main(): void {
  const draft: Draft = { name: "draft" };
  const pub: Public = { id: 1, name: "one" };
  const short: WithoutEmail = { id: 2, name: "two" };
  const frozen: Frozen = make(3);
  const full: Full = make(4);
  const roles: Roles = { admin: true, guest: false };
  const getters: Getters<Public> = { getId: () => pub.id, getName: () => pub.name };
  const element: ElementOf<string[]> = "element";
  const made: ReturnType<typeof make> = make(5);
  const args: Parameters<typeof make> = [6];
  let loaded: Awaited<ReturnType<typeof load>> = 0;
  console.log(draft.name, pub.id, short.name, frozen.email, full.id, roles.admin, roles.guest);
  console.log(getters.getId(), getters.getName(), element, made.name, args[0]);
  void load().then((n) => {
    loaded = n;
    console.log(loaded);
  });
}

main();
