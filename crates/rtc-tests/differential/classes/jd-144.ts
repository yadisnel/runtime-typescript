// divergence: JD-144
// An assignment to a method of a class through an interface.
interface Closer {
  close(): string;
}

class File implements Closer {
  close(): string {
    return "class";
  }
}

export function run(): string {
  const item: Closer = new File();
  try {
    item.close = () => "own";
    return item.close();
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "another error";
  }
}

console.log(run());
