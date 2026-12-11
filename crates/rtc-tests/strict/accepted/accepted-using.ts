// milestone: M1
class Resource implements Disposable {
  constructor(private readonly name: string) {
    console.log(`open ${this.name}`);
  }
  [Symbol.dispose](): void {
    console.log(`close ${this.name}`);
  }
}

class AsyncResource implements AsyncDisposable {
  async [Symbol.asyncDispose](): Promise<void> {
    await Promise.resolve();
    console.log("async close");
  }
}

async function main(): Promise<void> {
  {
    using a = new Resource("a");
    using b = new Resource("b");
    console.log("body", a instanceof Resource, b instanceof Resource);
  }
  {
    await using r = new AsyncResource();
    console.log("async body", r instanceof AsyncResource);
  }
}

void main();
