// milestone: M1
// Texts of addresses, and a deep copy that keeps the shape of the value.
console.log(encodeURIComponent("a b&ñ"), encodeURI("/a b?c=ñ&d"), decodeURIComponent("%C3%B1"));
for (const wrong of ["%", "%C3%28", "%E0%80%AF"]) {
  try {
    console.log(decodeURIComponent(wrong));
  } catch (e) {
    console.log(e instanceof URIError);
  }
}
try {
  console.log(encodeURIComponent("\ud800"));
} catch (e) {
  console.log(e instanceof URIError);
}
console.log(parseInt("12px"), parseInt("0x1F"), parseInt("z", 36), parseFloat(".5e1x"), isNaN(NaN), isFinite(1 / 0));
const original = { at: new Date(0), names: new Map([["a", [1, 2]]]), ids: new Set([1]), bytes: new Uint8Array([1, 2]) };
const copy = structuredClone(original);
copy.names.get("a")?.push(3);
copy.bytes[0] = 9;
console.log(original.names.get("a")?.length, copy.names.get("a")?.length, original.bytes[0], copy.at.getTime(), copy.ids.has(1));
