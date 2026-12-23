// A decorator of the older proposal, which takes the name of a property where the context comes.
function named(target: undefined, key: string | symbol) {}
function open<T>(target: T, key: string) {}
export class Form {
  @named
  title = "";
  @open
  body = "";
}
