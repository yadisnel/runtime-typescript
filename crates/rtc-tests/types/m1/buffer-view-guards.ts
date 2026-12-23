// `ArrayBuffer.isView` tells the views of a buffer from the other members of a union.
declare const text: ArrayBufferView | string;
if (ArrayBuffer.isView(text)) { text.byteLength; text.length; } else { text.length; text.byteLength; }
export function sizeOf(data: ArrayBuffer | Uint8Array | number[]): number {
  if (ArrayBuffer.isView(data)) return data.length + data.byteOffset;
  data.length;
  return Array.isArray(data) ? data.length : data.byteLength;
}
