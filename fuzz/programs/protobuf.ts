// The program of `fuzz/targets/protobuf.rs`: reads a message of Protocol Buffers and writes it again.
import type { Bytes } from "rt:bytes";
import { hex, protobuf } from "rt:encoding";
import { ValidationError } from "rt:validate";

interface Tree {
  a: i32;
  b: i64;
  c: u32;
  d: number;
  e: string;
  f: Bytes;
  g: u32[];
  h: u64[];
  i: [i32, string][];
  j?: Tree;
  l?: boolean;
  m?: Tree;
  n?: f32;
  o: Tree[];
  p: [string, Tree][];
}

const trees = protobuf.schema<Tree>(`syntax = "proto3";
message Tree {
  int32 a = 1; sint64 b = 2; fixed32 c = 3; double d = 4; string e = 5; bytes f = 6;
  repeated uint32 g = 7; repeated uint64 h = 8 [packed = false]; map<int32, string> i = 9; Tree j = 10;
  oneof k { bool l = 11; Tree m = 12; }
  optional float n = 13; repeated Tree o = 14; map<string, Tree> p = 15;
}`);

export function run(_form: string, text: string): string {
  let tree: Tree;
  try {
    tree = protobuf.decode(trees, hex.decode(text));
  } catch (error) {
    if (error instanceof ValidationError) {
      return error.issues.every(({ code }) => code === "depth") ? "too deep" : "another issue";
    }
    return error instanceof SyntaxError ? `${error.code}` : "another error";
  }
  const out = protobuf.encode(trees, tree);
  const again = protobuf.encode(trees, protobuf.decode(trees, out)).toHex();
  return again === out.toHex() ? again : `written as another: ${again}`;
}
