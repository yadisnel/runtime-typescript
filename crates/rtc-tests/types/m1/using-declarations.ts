class Handle {
  [Symbol.dispose](): void {}
}

class AsyncHandle {
  async [Symbol.asyncDispose](): Promise<void> {}
}

using handle = new Handle();
using nothing = null;
using plain = { label: "x" };

function sync(): void {
  await using later = new AsyncHandle();
}

async function run(): Promise<void> {
  await using first = new AsyncHandle();
  await using second = new Handle();
  await using wrong = { label: "y" };
}

function pick(value: number): void {
  switch (value) {
    case 0:
      using inCase = new Handle();
      break;
    default: {
      using inBlock = new Handle();
    }
  }
}

for (using item of [new Handle()]) {
  console.log(item);
}

export { handle, nothing, plain, sync, run, pick };
