// What a parameter's default reads is there when the function is called; a static field is given its value at once.
function made(shop = new Shop(), [first] = [new Shop()]) { return [shop, first]; }
class Early { static one = Shop.name1; static two = Shop.open; static three = () => Shop.name1; four = Shop.name1; }
class Shop { static name1 = "a"; static open(): void {} }
class Twice { get p(): number { return 1; } set p(value: number) {} set p(value: number) {} }
class Mixed { q(): void {} get q(): number { return 1; } }
declare const key: string;
const found = { [key]: 1 }[0];
abstract class Shape { abstract get side(): number; }
class Square extends Shape { side = 1; }
interface Clock { hour: number }
const clock = { hour: 1, get now(this: Clock) { return this.hour; }, set now(this: Clock, value) { this.hour = value; } };
clock.now = "a";
export { made, Early, Twice, Mixed, found, Square };
