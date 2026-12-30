// divergence: JD-123
// A clone takes no list of what to move.

const buffer = new ArrayBuffer(2);
const copy = structuredClone(buffer, { transfer: [buffer] });
console.log(buffer.byteLength, copy.byteLength);
