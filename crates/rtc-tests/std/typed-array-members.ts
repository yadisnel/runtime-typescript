// The members that the classes of typed arrays share.
const lines: string[] = [];

function kind(action: () => void): string {
  try {
    action();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? "RangeError" : error instanceof TypeError ? "TypeError" : "other";
  }
}

function constructions(): void {
  const buffer = new ArrayBuffer(12);
  lines.push(`${new Int16Array()} ${new Int16Array(2)} ${new Int16Array([1, 2])} ${new Int16Array(buffer).length}`);
  lines.push(`${new Int16Array(buffer, 4).length} ${new Int16Array(buffer, 4, 1).length} ${new Int16Array(buffer, 12).length}`);
  lines.push(`${new Uint8Array(new Int16Array([1, 256, -1]))} ${new Int16Array(new Int16Array([4, 5]))}`);
  lines.push(`${Int32Array.of(1, 2.5)} ${Int32Array.of()} ${Int32Array.from([3, 4])}`);
  lines.push(`${Int32Array.from(["a", "bc"], (text, index) => text.length + index)}`);
  lines.push(`${Uint8Array.from(new Float32Array([1.5, 300]))} ${BigInt64Array.of(5n)} ${BigUint64Array.from([1n])}`);
  lines.push(`${Int32Array.BYTES_PER_ELEMENT} ${new Float64Array(1).BYTES_PER_ELEMENT} ${Float16Array.BYTES_PER_ELEMENT}`);
  lines.push(kind(() => new Int16Array(buffer, 1)), kind(() => new Int16Array(buffer, 14)));
  lines.push(kind(() => new Int16Array(buffer, 0, 7)), kind(() => new Int16Array(new ArrayBuffer(3))));
  lines.push(kind(() => new Int16Array(-1)), kind(() => new Int16Array(buffer, -2)), kind(() => new Int16Array(NaN)));
}

function searches(): void {
  const values = new Float32Array([1, 2, NaN, 2, 0]);
  lines.push(`${values.at(0)} ${values.at(-2)} ${values.at(5)} ${values.at(-6)} ${values.at(1.9)}`);
  lines.push(`${values.includes(2)} ${values.includes(NaN)} ${values.includes(1, 1)} ${values.includes(0, -1)}`);
  lines.push(`${values.indexOf(2)} ${values.indexOf(2, 2)} ${values.indexOf(NaN)} ${values.indexOf(2, -99)} ${values.indexOf(1, 9)}`);
  lines.push(`${values.lastIndexOf(2)} ${values.lastIndexOf(2, 2)} ${values.lastIndexOf(2, -3)} ${values.lastIndexOf(1, -9)}`);
  lines.push(`${values.lastIndexOf(0, 99)} ${values.lastIndexOf(1, undefined)} ${values.lastIndexOf(0, undefined)}`);
  lines.push(`${values.find((value) => value > 1)} ${values.findIndex((value) => value > 1)} ${values.find(() => false)}`);
  lines.push(`${values.findLast((value) => value > 0)} ${values.findLastIndex((value) => value > 0)}`);
  lines.push(`${values.findLastIndex(() => false)} ${values.findLast(() => false)}`);
  lines.push(`${values.every((value) => value < 9)} ${values.some((value) => value === 0)} ${values.some(() => false)}`);
  lines.push(`${new Int8Array().every(() => false)} ${values.every((value) => value === value || value !== value)}`);
}

function walks(): void {
  const values = new Uint8Array([1, 2, 3, 4]);
  values.forEach((value, index, array) => lines.push(`${value} ${index} ${array.length}`));
  lines.push(`${values.map((value) => value * 100)} ${values.filter((value) => value % 2 === 0)}`);
  lines.push(`${values.map((value, index, array) => value + index + array.length)} ${values.filter(() => false).length}`);
  lines.push(`${values.reduce((sum, value) => sum + value)} ${values.reduce((sum, value) => sum + value, 10)}`);
  lines.push(values.reduce((text, value, index) => `${text}${value}${index}`, ">"));
  lines.push(values.reduceRight((text, value, index) => `${text}${value}${index}`, ">"));
  lines.push(`${values.reduceRight((sum, value) => sum - value)}`);
  lines.push(kind(() => new Uint8Array().reduce((sum) => sum)), kind(() => new Uint8Array().reduceRight((sum) => sum)));
  lines.push(`${new Uint8Array().reduce((sum) => sum, 4)} ${new Uint8Array([6]).reduceRight(() => 0)}`);
  const words = new BigInt64Array([3n, 4n]);
  lines.push(`${words.map((value) => value * -2n)} ${words.reduce((sum, value) => sum + value, 1n)}`);
}

function changes(): void {
  const values = new Int16Array([1, 2, 3, 4, 5]);
  lines.push(`${values.copyWithin(0, 3)} ${values.copyWithin(1, 0, 3)} ${values.copyWithin(-2, -4, -3)}`);
  lines.push(`${values.fill(7, 1, 3)} ${values.fill(8, -1)} ${values.fill(0)} ${values.fill(1, 3, 1)}`);
  values.set([1, 2, 3]);
  values.set(new Uint8Array([200, 201]), 3);
  lines.push(`${values}`);
  values.set(values.subarray(0, 3), 1);
  lines.push(`${values} ${values.reverse()} ${values}`);
  const bytes = new Uint8Array(values.buffer);
  bytes.set(new Int16Array(values.buffer, 0, 3), 1);
  lines.push(`${bytes}`);
  lines.push(kind(() => values.set([1], 5)), kind(() => values.set([1], -1)), kind(() => values.set([], 5)));
}

function copies(): void {
  const values = new Int32Array([5, -1, 40, 3]);
  lines.push(`${values.slice(1)} ${values.slice(-2, -1)} ${values.slice(3, 1).length} ${values.slice().buffer === values.buffer}`);
  const part = values.subarray(1, 3);
  part[0] = 6;
  lines.push(`${part} ${values} ${part.byteOffset} ${part.subarray(1)} ${part.subarray(1).byteOffset} ${part.subarray(5).length}`);
  lines.push(`${values.toReversed()} ${values.toSorted()} ${values.with(-1, 9)} ${values}`);
  lines.push(`${values.toSorted((a, b) => b - a)} ${values.sort((a, b) => b - a)} ${values.sort()}`);
  lines.push(kind(() => values.with(4, 1)), kind(() => values.with(-5, 1)));
  lines.push(`${new Float64Array([3, NaN, -0, 0, -Infinity, 1]).sort().join(" ")}`);
  lines.push(`${Object.is(new Float64Array([0, -0]).sort()[0], -0)} ${new BigUint64Array([3n, 1n]).sort()}`);
  lines.push(`${values.join("-")} ${values.join("")} ${values.toString()} ${new Uint8Array().join()}|`);
}

function shrinks(): void {
  const buffer = new ArrayBuffer(4, { maxByteLength: 4 });
  const values = new Uint8Array(buffer);
  values.set([1, 2, 3, 4]);
  let seen = 0;
  values.forEach(() => {
    seen += 1;
    buffer.resize(2);
  });
  lines.push(`${seen === 2 || seen === 4} ${values}`);
}

export function run(): string {
  lines.length = 0;
  constructions();
  searches();
  walks();
  changes();
  copies();
  shrinks();
  return lines.join("\n");
}
