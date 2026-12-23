// `ArrayBuffer`: its members, its limits and what its views see when it changes.
const lines: string[] = [];

function kind(action: () => void): string {
  try {
    action();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? "RangeError" : error instanceof TypeError ? "TypeError" : "other";
  }
}

function state(buffer: ArrayBuffer): string {
  return `${buffer.byteLength} ${buffer.maxByteLength} ${buffer.resizable} ${buffer.detached}`;
}

function members(): void {
  const fixed = new ArrayBuffer(8);
  const resizable = new ArrayBuffer(4, { maxByteLength: 16 });
  lines.push(state(fixed), state(resizable), state(new ArrayBuffer(3.9)), state(new ArrayBuffer(NaN)));
  lines.push(state(new ArrayBuffer(2, {})), state(new ArrayBuffer(0, { maxByteLength: 0 })));
  lines.push(kind(() => new ArrayBuffer(-1)));
  lines.push(kind(() => new ArrayBuffer(5, { maxByteLength: 4 })));
  lines.push(kind(() => new ArrayBuffer(1, { maxByteLength: -4 })));
  lines.push(kind(() => new ArrayBuffer(Infinity)), kind(() => new ArrayBuffer(7e15)));
  lines.push(kind(() => fixed.resize(4)), kind(() => resizable.resize(17)), kind(() => resizable.resize(-1)));
}

function views(): void {
  const buffer = new ArrayBuffer(2);
  lines.push(`${ArrayBuffer.isView(new Uint8Array(1))} ${ArrayBuffer.isView(new DataView(buffer))}`);
  lines.push(`${ArrayBuffer.isView(buffer)} ${ArrayBuffer.isView(3)} ${ArrayBuffer.isView([1])}`);
  lines.push(`${ArrayBuffer.isView(null)} ${ArrayBuffer.isView("text")} ${ArrayBuffer.isView(undefined)}`);
}

function slices(): void {
  const bytes = new Uint8Array([1, 2, 3, 4, 5]);
  const { buffer } = bytes;
  const cut = (start?: number, end?: number): string => new Uint8Array(buffer.slice(start, end)).join();
  lines.push(cut(), cut(2), cut(-2), cut(1, 3), cut(1, -1), cut(4, 2), cut(-99, 99), cut(NaN, Infinity));
  const copy = new Uint8Array(buffer.slice(0));
  copy[0] = 9;
  lines.push(`${bytes[0]} ${copy[0]}`);
}

function resizes(): void {
  const buffer = new ArrayBuffer(4, { maxByteLength: 8 });
  const whole = new Uint8Array(buffer);
  const part = new Uint8Array(buffer, 1, 2);
  const words = new Uint16Array(buffer, 2);
  whole.fill(7);
  lines.push(`${whole.length} ${part.length} ${words.length} ${words.byteOffset}`);
  buffer.resize(7);
  lines.push(`${whole} ${part} ${words} ${words.byteLength}`);
  buffer.resize(2);
  lines.push(`${whole} ${part.length} ${part.byteLength} ${part.byteOffset} ${part[0]} ${words.length}`);
  buffer.resize(1);
  lines.push(`${words.length} ${words.byteOffset} ${whole[1]} ${kind(() => part.fill(1))}`);
  buffer.resize(8);
  lines.push(`${whole} ${part} ${words} ${state(buffer)}`);
}

function transfers(): void {
  const first = new ArrayBuffer(4, { maxByteLength: 8 });
  const view = new Uint8Array(first);
  view.set([1, 2, 3, 4]);
  const second = first.transfer();
  lines.push(`${state(first)} | ${state(second)} | ${view.length} ${view[0]} ${new Uint8Array(second)}`);
  const third = second.transferToFixedLength();
  lines.push(`${state(second)} | ${state(third)} | ${new Uint8Array(third)}`);
  const longer = third.transfer(6);
  lines.push(`${state(third)} | ${state(longer)} | ${new Uint8Array(longer)}`);
  const shorter = longer.transfer(2);
  lines.push(`${state(shorter)} ${new Uint8Array(shorter)}`);
  lines.push(kind(() => longer.transfer()), kind(() => longer.slice()), kind(() => first.resize(1)));
  lines.push(kind(() => new Uint8Array(longer)), kind(() => new DataView(longer)), kind(() => view.fill(0)));
  const bounded = new ArrayBuffer(1, { maxByteLength: 2 });
  lines.push(kind(() => bounded.transfer(3)), state(bounded.transferToFixedLength(3)));
}

export function run(): string {
  lines.length = 0;
  members();
  views();
  slices();
  resizes();
  transfers();
  return lines.join("\n");
}
