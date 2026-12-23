// The receiver escapes: a method keeps `this`, a constructor registers its object, an arrow holds it.
const live: Node1[] = [];
class Node1 {
  id = 1;
  enter(): void {
    live.push(this);
  }
}
class Service {
  name = "s";
  constructor() {
    services.push(this);
  }
}
const services: Service[] = [];
class Clock {
  at = 0;
  start(): void {
    setTimeout(() => {
      this.at = 1;
    }, 5);
  }
}
// The server calls it for each request.
export function fetch(): number {
  const node = new Node1();
  node.enter();
  const service = new Service();
  const clock = new Clock();
  clock.start();
  return node.id + service.name.length + clock.at;
}
