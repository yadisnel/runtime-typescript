// An optional property written through a type that takes any object: a class and the ones that extend it keep it at one
// place, and an error of the runtime has no room for it (JD-046).

interface Link {
  next?: Link;
}

class Base {
  flag = true;
}

class Leaf extends Base {
  name = "leaf";
}

class Status extends Error {
  status = 404;
}

function follow(value: object): boolean {
  const link: Link = value;
  link.next = {};
  return link.next !== undefined;
}

function code(value: object): string {
  try {
    return `${follow(value)}`;
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "?";
  }
}

export function run(): string {
  const leaf = new Leaf();
  const status = new Status("lost");
  const lines = [code(new Base()), code(leaf), code(status), code(new RangeError("far"))];
  const base: Base = leaf;
  lines.push(`${base.flag} ${leaf.name}`, `${status.status} ${status.message}`);
  return lines.join("\n");
}
