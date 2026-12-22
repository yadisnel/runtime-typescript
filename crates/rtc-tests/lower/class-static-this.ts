// `this` in a static member is the class of the call, and a subclass that is written has a static field of its own.

class Model {
  static table = "models";
  static count = 0;
  static #made = 0;
  static describe(): string {
    return `${this.table}:${this.count}`;
  }
  static add(): string {
    this.count += 1;
    Model.#made += 1;
    return this.describe() + Model.#made;
  }
  static get label(): string {
    return `[${this.table}]`;
  }
  static set label(value: string) {
    this.table = value;
  }
}

class User extends Model {
  static override table = "users";
}

class Admin extends User {
  static override describe(): string {
    return `admin ${super.describe()}`;
  }
}

function local(start: number): string {
  class Base {
    static n = start;
    static grow(): number {
      this.n += 1;
      return this.n;
    }
  }
  class Sub extends Base {}
  const first = Sub.grow();
  return `${first} ${Sub.grow()} ${Base.n} ${Base.grow()} ${Sub.n}`;
}

export function run(): string {
  let out = `${Model.add()} ${User.add()} ${User.add()} ${Admin.add()} ${Model.add()}\n`;
  out += `${Model.count} ${User.count} ${Admin.count} ${User.label}\n`;
  User.label = "people";
  return `${out}${Model.table} ${User.table} ${Admin.table} ${Admin.label}\n${local(5)}`;
}
