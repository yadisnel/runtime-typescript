// An optional chain gives `undefined` at the first link without a value, and evaluates nothing after it.
interface Address {
  city: string;
  zip?: number;
}

interface Person {
  name: string;
  address?: Address;
  greet?: (other: string) => string;
  friends: { best: Person | null };
}

function city(person: Person | null | undefined): string {
  return person?.address?.city ?? "nowhere";
}

function length(items: number[] | undefined): number {
  return items?.length ?? -1;
}

function choose(many: boolean): number[] | undefined {
  return many ? [4, 5] : undefined;
}

export function run(): string {
  let calls = 0;
  const count = (): string => {
    calls++;
    return "you";
  };
  const ada: Person = { name: "Ada", friends: { best: null } };
  const bob: Person = {
    name: "Bob",
    address: { city: "Rome" },
    greet: (other) => `hello ${other}`,
    friends: { best: ada },
  };
  let out = `${city(ada)} ${city(bob)} ${city(null)} ${city(undefined)}`;
  out += `;${ada.greet?.(count())} ${bob.greet?.(count())} ${calls}`;
  out += `;${bob.friends.best?.friends.best?.name} ${bob.friends.best?.name} ${bob.address?.zip}`;
  out += `;${length(undefined)} ${length([1, 2])}`;
  out += `;${choose(true)?.[1]} ${choose(true)?.[9]} ${choose(false)?.[1]} ${choose(true)?.push(1)}`;
  return out;
}
