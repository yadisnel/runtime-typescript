// milestone: M3
function logged<T extends new (...args: never[]) => object>(target: T, context: ClassDecoratorContext<T>): T {
  console.log(`decorated ${String(context.name)}`);
  return target;
}

@logged
class User {
  id = 1;
  name = "ada";
}

console.log(new User().name);
