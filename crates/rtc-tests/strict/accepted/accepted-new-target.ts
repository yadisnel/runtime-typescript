// milestone: M1
class Base {
  readonly created: string;
  constructor() {
    this.created = new.target.name;
  }
}

class Derived extends Base {}

function main(): void {
  console.log(new Base().created, new Derived().created);
}

main();
