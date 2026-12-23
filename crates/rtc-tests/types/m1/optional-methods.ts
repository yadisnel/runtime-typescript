class Source {
  close?(): number;
  flush?(): string {
    return "flushed";
  }
}

class Careful extends Source {
  override close(): number {
    return 1;
  }
}

const source = new Source();
source.close();
source.flush();
const maybe: number | undefined = source.close?.();
const wrong: number = source.close?.();
const sure: number = new Careful().close();
const held: () => number = source.close;
if (source.close) {
  source.close();
}
const plain: { close(): number } = source;
const open: { close?(): number } = source;

export { held, maybe, open, plain, sure, wrong };
