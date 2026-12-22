// milestone: M1
// Conversions to the width of the element, views of one buffer, and growth.
const bytes = new Uint8Array([1, 256, -1, 2.9]);
console.log(bytes.join(), new Uint8ClampedArray([300, -5, 1.5, 2.5]).join(), new Int8Array([200]).join());
const buffer = new ArrayBuffer(8, { maxByteLength: 16 });
const view = new DataView(buffer);
view.setFloat64(0, Math.PI);
const all = new Uint8Array(buffer);
console.log(all.join(" "), view.getFloat64(0) === Math.PI, view.getInt16(0, true));
buffer.resize(12);
console.log(all.length, buffer.resizable, buffer.byteLength);
const moved = buffer.transfer(4);
console.log(buffer.detached, all.length, moved.byteLength);
console.log(new Float16Array([1.1]).join(), new Float32Array([1.1])[0] === Math.fround(1.1), new BigUint64Array([-1n]).join());
const part = new Int32Array([5, 3, 9, 1]).subarray(1, 3);
part.sort().fill(7, 1);
console.log(part.join(), part.byteOffset, part.with(0, 8).join(), part.toReversed().join());
