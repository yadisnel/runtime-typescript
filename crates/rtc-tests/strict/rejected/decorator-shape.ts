// milestone: M3
function withId<T extends new (...args: never[]) => object>(target: T, _context: ClassDecoratorContext<T>) {
  return class extends target {
    id = 1;
  };
}

@withId
class User {
  name = "ada";
}

console.log(new User().name);
