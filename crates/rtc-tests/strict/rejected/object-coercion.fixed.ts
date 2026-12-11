// milestone: M1
class User {
  constructor(readonly name: string) {}
}

const user = new User("ada");
console.log(`hello ${user.name}`);
