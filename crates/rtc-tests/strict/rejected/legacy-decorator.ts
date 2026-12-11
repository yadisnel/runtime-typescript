// milestone: M3
function inject(_target: object, _key: string | symbol | undefined, _index: number): void {}

class Service {
  constructor(@inject readonly name: string) {}
}

console.log(new Service("db").name);
