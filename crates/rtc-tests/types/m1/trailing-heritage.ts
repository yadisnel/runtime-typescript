class Base {}
interface Shape {}
class Trailing extends Base, {
}
class Both extends Base, implements Shape, {
}
class Empty extends Base implements {
}
class Fine extends Base implements Shape {
}
export const all = [new Trailing(), new Both(), new Empty(), new Fine()];
