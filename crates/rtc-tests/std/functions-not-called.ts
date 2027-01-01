// Functions inside another one that nothing calls, which name each other.

function plain(): string {
  function word(text: string): string {
    return `${text}!`;
  }
  function unused(): string {
    return word("a");
  }
  return "plain";
}

function captures(count: number): string {
  function twice(): number {
    return count * 2;
  }
  async function unused(): Promise<number> {
    return twice() + unusedToo();
  }
  function unusedToo(): number {
    return twice();
  }
  return `captures ${count}`;
}

function half(): string {
  function word(text: string): string {
    return `${text}!`;
  }
  function unused(): string {
    return word("a");
  }
  return word("half");
}

export async function run(): Promise<string> {
  async function inner(): Promise<string> {
    function word(): string {
      return "inner";
    }
    async function unused(): Promise<string> {
      return word();
    }
    return "async";
  }
  return [plain(), captures(2), half(), await inner()].join("\n");
}
