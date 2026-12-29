+++
severity = "error"
summary = "The text of `protobuf.schema` is no schema of proto3, or the type of the message is another."
help = "Write the text of a file of proto3 in the call or in a constant, and a type with a property for each field of its message."
+++

The compiler reads the text of `protobuf.schema`, so it has to know it: a literal, or a constant that holds one. The message is the one with the name of the type. A file with one message that is in no other needs no name. Each field is a property with its name in JSON, `unitPrice` for `unit_price`. A field that may have no value, which is a message, an `optional` or a member of a `oneof`, is an optional property.

```ts wrong
import { protobuf } from "rt:encoding";

interface Item {
  id: i64;
  name: string;
}

export const items = protobuf.schema<Item>(`syntax = "proto3";
message Item {
  int64 id = 1;
  repeated string names = 2;
}`);
```

```ts right
import { protobuf } from "rt:encoding";

interface Item {
  id: i64;
  names: string[];
}

export const items = protobuf.schema<Item>(`syntax = "proto3";
message Item {
  int64 id = 1;
  repeated string names = 2;
}`);
```
