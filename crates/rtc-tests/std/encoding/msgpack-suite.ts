// The cases of msgpack-test-suite (027 SC-001), by Yusuke Kawasaki, under the MIT licence: commit
// e04f6edeaae589c768d6b70fcce80aa786b7800e of kawanet/msgpack-test-suite.

import { Bytes } from "rt:bytes";
import { hex, msgpack } from "rt:encoding";

interface Any {
  value: unknown;
}

/** The file of the case, what its value is, the value and the forms of it. */
const CASES: readonly [file: string, kind: string, value: string, forms: string][] = [
  ["10.nil", "json", "null", "c0"],
  ["11.bool", "json", "false", "c2"],
  ["11.bool", "json", "true", "c3"],
  ["12.binary", "binary", "", "c400 c50000 c600000000"],
  ["12.binary", "binary", "01", "c40101 c5000101 c60000000101"],
  ["12.binary", "binary", "00ff", "c40200ff c5000200ff c60000000200ff"],
  ["20.number-positive", "number", "0", "00 cc00 cd0000 ce00000000 cf0000000000000000 d000 d10000 d200000000 d30000000000000000 ca00000000 cb0000000000000000"],
  ["20.number-positive", "number", "1", "01 cc01 cd0001 ce00000001 cf0000000000000001 d001 d10001 d200000001 d30000000000000001 ca3f800000 cb3ff0000000000000"],
  ["20.number-positive", "number", "127", "7f cc7f cd007f ce0000007f cf000000000000007f d07f d1007f d20000007f d3000000000000007f"],
  ["20.number-positive", "number", "128", "cc80 cd0080 ce00000080 cf0000000000000080 d10080 d200000080 d30000000000000080"],
  ["20.number-positive", "number", "255", "ccff cd00ff ce000000ff cf00000000000000ff d100ff d2000000ff d300000000000000ff"],
  ["20.number-positive", "number", "256", "cd0100 ce00000100 cf0000000000000100 d10100 d200000100 d30000000000000100"],
  ["20.number-positive", "number", "65535", "cdffff ce0000ffff cf000000000000ffff d20000ffff d3000000000000ffff"],
  ["20.number-positive", "number", "65536", "ce00010000 cf0000000000010000 d200010000 d30000000000010000"],
  ["20.number-positive", "number", "2147483647", "ce7fffffff cf000000007fffffff d27fffffff d3000000007fffffff"],
  ["20.number-positive", "number", "2147483648", "ce80000000 cf0000000080000000 d30000000080000000 ca4f000000 cb41e0000000000000"],
  ["20.number-positive", "number", "4294967295", "ceffffffff cf00000000ffffffff d300000000ffffffff cb41efffffffe00000"],
  ["21.number-negative", "number", "-1", "ff d0ff d1ffff d2ffffffff d3ffffffffffffffff cabf800000 cbbff0000000000000"],
  ["21.number-negative", "number", "-32", "e0 d0e0 d1ffe0 d2ffffffe0 d3ffffffffffffffe0 cac2000000 cbc040000000000000"],
  ["21.number-negative", "number", "-33", "d0df d1ffdf d2ffffffdf d3ffffffffffffffdf"],
  ["21.number-negative", "number", "-128", "d080 d1ff80 d2ffffff80 d3ffffffffffffff80"],
  ["21.number-negative", "number", "-256", "d1ff00 d2ffffff00 d3ffffffffffffff00"],
  ["21.number-negative", "number", "-32768", "d18000 d2ffff8000 d3ffffffffffff8000"],
  ["21.number-negative", "number", "-65536", "d2ffff0000 d3ffffffffffff0000"],
  ["21.number-negative", "number", "-2147483648", "d280000000 d3ffffffff80000000 cbc1e0000000000000"],
  ["22.number-float", "number", "0.5", "ca3f000000 cb3fe0000000000000"],
  ["22.number-float", "number", "-0.5", "cabf000000 cbbfe0000000000000"],
  ["23.number-bignum", "big", "4294967296", "cf0000000100000000 d30000000100000000 ca4f800000 cb41f0000000000000"],
  ["23.number-bignum", "big", "-4294967296", "d3ffffffff00000000 cbc1f0000000000000"],
  ["23.number-bignum", "big", "281474976710656", "cf0001000000000000 d30001000000000000 ca57800000 cb42f0000000000000"],
  ["23.number-bignum", "big", "-281474976710656", "d3ffff000000000000 cad7800000 cbc2f0000000000000"],
  ["23.number-bignum", "big", "9223372036854775807", "d37fffffffffffffff cf7fffffffffffffff"],
  ["23.number-bignum", "big", "-9223372036854775807", "d38000000000000001"],
  ["23.number-bignum", "big", "9223372036854775808", "cf8000000000000000"],
  ["23.number-bignum", "big", "-9223372036854775808", "d38000000000000000"],
  ["23.number-bignum", "big", "18446744073709551615", "cfffffffffffffffff"],
  ["30.string-ascii", "json", "\"\"", "a0 d900 da0000 db00000000"],
  ["30.string-ascii", "json", "\"a\"", "a161 d90161 da000161 db0000000161"],
  ["30.string-ascii", "json", "\"1234567890123456789012345678901\"", "bf31323334353637383930313233343536373839303132333435363738393031 d91f31323334353637383930313233343536373839303132333435363738393031 da001f31323334353637383930313233343536373839303132333435363738393031"],
  ["30.string-ascii", "json", "\"12345678901234567890123456789012\"", "d9203132333435363738393031323334353637383930313233343536373839303132 da00203132333435363738393031323334353637383930313233343536373839303132"],
  ["31.string-utf8", "json", "\"Кириллица\"", "b2d09ad0b8d180d0b8d0bbd0bbd0b8d186d0b0 d912d09ad0b8d180d0b8d0bbd0bbd0b8d186d0b0"],
  ["31.string-utf8", "json", "\"ひらがな\"", "ace381b2e38289e3818ce381aa d90ce381b2e38289e3818ce381aa"],
  ["31.string-utf8", "json", "\"한글\"", "a6ed959ceab880 d906ed959ceab880"],
  ["31.string-utf8", "json", "\"汉字\"", "a6e6b189e5ad97 d906e6b189e5ad97"],
  ["31.string-utf8", "json", "\"漢字\"", "a6e6bca2e5ad97 d906e6bca2e5ad97"],
  ["32.string-emoji", "json", "\"❤\"", "a3e29da4 d903e29da4"],
  ["32.string-emoji", "json", "\"🍺\"", "a4f09f8dba d904f09f8dba"],
  ["40.array", "json", "[]", "90 dc0000 dd00000000"],
  ["40.array", "json", "[1]", "9101 dc000101 dd0000000101"],
  ["40.array", "json", "[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]", "9f0102030405060708090a0b0c0d0e0f dc000f0102030405060708090a0b0c0d0e0f dd0000000f0102030405060708090a0b0c0d0e0f"],
  ["40.array", "json", "[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]", "dc00100102030405060708090a0b0c0d0e0f10 dd000000100102030405060708090a0b0c0d0e0f10"],
  ["40.array", "json", "[\"a\"]", "91a161 dc0001a161 dd00000001a161"],
  ["41.map", "json", "{}", "80 de0000 df00000000"],
  ["41.map", "json", "{\"a\":1}", "81a16101 de0001a16101 df00000001a16101"],
  ["41.map", "json", "{\"a\":\"A\"}", "81a161a141 de0001a161a141 df00000001a161a141"],
  ["42.nested", "json", "[[]]", "9190 dc0001dc0000 dd00000001dd00000000"],
  ["42.nested", "json", "[{}]", "9180 dc000180 dd0000000180"],
  ["42.nested", "json", "{\"a\":{}}", "81a16180 de0001a161de0000 df00000001a161df00000000"],
  ["42.nested", "json", "{\"a\":[]}", "81a16190 de0001a16190 df00000001a16190"],
  ["50.timestamp", "time", "1514862245000", "d6ff5a4af6a5"],
  ["50.timestamp", "time", "1514862245678", "d7ffa1dcd7c85a4af6a5"],
  ["50.timestamp", "time", "2147483647999", "d7ffee6b27fc7fffffff"],
  ["50.timestamp", "time", "2147483648000", "d6ff80000000"],
  ["50.timestamp", "time", "2147483648000", "d7ff0000000480000000"],
  ["50.timestamp", "time", "4294967295000", "d6ffffffffff"],
  ["50.timestamp", "time", "4294967295999", "d7ffee6b27fcffffffff"],
  ["50.timestamp", "time", "4294967296000", "d7ff0000000100000000"],
  ["50.timestamp", "time", "17179869183999", "d7ffee6b27ffffffffff"],
  ["50.timestamp", "time", "17179869184000", "c70cff000000000000000400000000"],
  ["50.timestamp", "time", "-1000", "c70cff00000000ffffffffffffffff"],
  ["50.timestamp", "time", "-1", "c70cff3b9ac9ffffffffffffffffff"],
  ["50.timestamp", "time", "0", "d6ff00000000"],
  ["50.timestamp", "time", "0", "d7ff0000000400000000"],
  ["50.timestamp", "time", "1000", "d6ff00000001"],
  ["50.timestamp", "time", "-2208988800001", "c70cff3b9ac9ffffffffff7c55817f"],
  ["50.timestamp", "time", "-2208988800000", "c70cff00000000ffffffff7c558180"],
  ["50.timestamp", "time", "-62167219200000", "c70cff00000000fffffff1868b8400"],
  ["50.timestamp", "time", "253402300799999", "c70cff3b9ac9ff0000003afff4417f"],
  ["60.ext", "ext", "1", "d40110"],
  ["60.ext", "ext", "2", "d5022021"],
  ["60.ext", "ext", "3", "d60330313233"],
  ["60.ext", "ext", "4", "d7044041424344454647"],
  ["60.ext", "ext", "5", "d805505152535455565758595a5b5c5d5e5f"],
  ["60.ext", "ext", "6", "c70006 c8000006 c90000000006"],
  ["60.ext", "ext", "7", "c70307707172 c8000307707172 c90000000307707172"],
];

/** The value that the bytes of `form` are, inside an object. */
function readAny(form: string): unknown {
  return msgpack.decode<Any>(hex.decode(`81a576616c7565${form}`)).value;
}

/** The text of the integer of 64 bits, or of the number, that `form` is. */
function readBig(form: string, value: string): string {
  const data = hex.decode(form);
  if (form.startsWith("ca") || form.startsWith("cb")) {
    return BigInt(msgpack.decode<number>(data)).toString();
  }
  return value.startsWith("-") ? `${msgpack.decode<i64>(data)}` : `${msgpack.decode<u64>(data)}`;
}

function shown(kind: string, value: string, form: string): string {
  if (kind === "big") {
    return readBig(form, value);
  }
  const read = readAny(form);
  if (read instanceof Date) {
    return `${read.getTime()}`;
  }
  if (read instanceof Bytes) {
    return read.toHex();
  }
  return JSON.stringify(read) ?? "undefined";
}

function result(kind: string, value: string, form: string): string {
  try {
    return shown(kind, value, form);
  } catch (error) {
    return error instanceof SyntaxError ? "refused" : `${error}`;
  }
}

export function run(): string {
  const read = new Map<string, number>();
  const wrong: string[] = [];
  for (const [file, kind, value, forms] of CASES) {
    // No type of the program is an extension of an application.
    const expected = kind === "ext" ? "refused" : value;
    for (const form of forms.split(" ")) {
      const found = result(kind, value, form);
      if (found === expected) {
        read.set(file, (read.get(file) ?? 0) + 1);
      } else {
        wrong.push(`${file} ${form}: ${found}, not ${expected}`);
      }
    }
  }
  return [...[...read].map(([file, count]) => `${file} ${count}`), ...wrong].join("\n");
}
