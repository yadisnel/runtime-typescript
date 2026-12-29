// Cases of the conformance suite of Protocol Buffers for proto3 (027 SC-001), with the names that they have there:
// `conformance/binary_json_conformance_suite.cc` of protocolbuffers/protobuf at
// a79f2d2e9fadd75e94f3fe40a0399bf0a5d90551, under its licence.

import type { Bytes } from "rt:bytes";
import { hex, protobuf } from "rt:encoding";

interface Message {
  oneDouble: number;
  manyDouble: number[];
  apartDouble: number[];
  oneFloat: f32;
  manyFloat: f32[];
  apartFloat: f32[];
  oneInt64: i64;
  manyInt64: i64[];
  apartInt64: i64[];
  oneUint64: u64;
  manyUint64: u64[];
  apartUint64: u64[];
  oneInt32: i32;
  manyInt32: i32[];
  apartInt32: i32[];
  oneUint32: u32;
  manyUint32: u32[];
  apartUint32: u32[];
  oneFixed64: u64;
  manyFixed64: u64[];
  apartFixed64: u64[];
  oneFixed32: u32;
  manyFixed32: u32[];
  apartFixed32: u32[];
  oneSfixed64: i64;
  manySfixed64: i64[];
  apartSfixed64: i64[];
  oneSfixed32: i32;
  manySfixed32: i32[];
  apartSfixed32: i32[];
  oneBool: boolean;
  manyBool: boolean[];
  apartBool: boolean[];
  oneSint32: i32;
  manySint32: i32[];
  apartSint32: i32[];
  oneSint64: i64;
  manySint64: i64[];
  apartSint64: i64[];
  oneString: string;
  manyString: string[];
  oneBytes: Bytes;
  manyBytes: Bytes[];
  oneKind: i32;
  manyKind: i32[];
  apartKind: i32[];
  nested?: Message;
}

const messages = protobuf.schema<Message>(`syntax = "proto3";
enum Kind { FOO = 0; BAR = 1; BAZ = 2; NEG = -1; }
message Message {
  double one_double = 1;
  repeated double many_double = 31;
  repeated double apart_double = 61 [packed = false];
  float one_float = 2;
  repeated float many_float = 32;
  repeated float apart_float = 62 [packed = false];
  int64 one_int64 = 3;
  repeated int64 many_int64 = 33;
  repeated int64 apart_int64 = 63 [packed = false];
  uint64 one_uint64 = 4;
  repeated uint64 many_uint64 = 34;
  repeated uint64 apart_uint64 = 64 [packed = false];
  int32 one_int32 = 5;
  repeated int32 many_int32 = 35;
  repeated int32 apart_int32 = 65 [packed = false];
  uint32 one_uint32 = 6;
  repeated uint32 many_uint32 = 36;
  repeated uint32 apart_uint32 = 66 [packed = false];
  fixed64 one_fixed64 = 7;
  repeated fixed64 many_fixed64 = 37;
  repeated fixed64 apart_fixed64 = 67 [packed = false];
  fixed32 one_fixed32 = 8;
  repeated fixed32 many_fixed32 = 38;
  repeated fixed32 apart_fixed32 = 68 [packed = false];
  sfixed64 one_sfixed64 = 9;
  repeated sfixed64 many_sfixed64 = 39;
  repeated sfixed64 apart_sfixed64 = 69 [packed = false];
  sfixed32 one_sfixed32 = 10;
  repeated sfixed32 many_sfixed32 = 40;
  repeated sfixed32 apart_sfixed32 = 70 [packed = false];
  bool one_bool = 11;
  repeated bool many_bool = 41;
  repeated bool apart_bool = 71 [packed = false];
  sint32 one_sint32 = 12;
  repeated sint32 many_sint32 = 42;
  repeated sint32 apart_sint32 = 72 [packed = false];
  sint64 one_sint64 = 13;
  repeated sint64 many_sint64 = 43;
  repeated sint64 apart_sint64 = 73 [packed = false];
  string one_string = 14;
  repeated string many_string = 44;
  bytes one_bytes = 15;
  repeated bytes many_bytes = 45;
  Kind one_kind = 16;
  repeated Kind many_kind = 46;
  repeated Kind apart_kind = 76 [packed = false];
  Message nested = 18;
}`);

/** The name of each case and the bytes that are no message. */
const REFUSED: readonly [name: string, bytes: string][] = [
  ["PrematureEofBeforeKnownNonRepeatedValue.DOUBLE", "09"],
  ["PrematureEofInsideKnownNonRepeatedValue.DOUBLE", "0961626364656667"],
  ["PrematureEofBeforeKnownRepeatedValue.DOUBLE", "f901"],
  ["PrematureEofInsideKnownRepeatedValue.DOUBLE", "f90161626364656667"],
  ["PrematureEofBeforeUnknownValue.DOUBLE", "d129"],
  ["PrematureEofInsideUnknownValue.DOUBLE", "d12961626364656667"],
  ["PrematureEofInPackedFieldValue.DOUBLE", "fa010761626364656667"],
  ["PrematureEofInPackedField.DOUBLE", "fa0101"],
  ["PrematureEofBeforeKnownNonRepeatedValue.FLOAT", "15"],
  ["PrematureEofInsideKnownNonRepeatedValue.FLOAT", "15616263"],
  ["PrematureEofBeforeKnownRepeatedValue.FLOAT", "8502"],
  ["PrematureEofInsideKnownRepeatedValue.FLOAT", "8502616263"],
  ["PrematureEofBeforeUnknownValue.FLOAT", "d529"],
  ["PrematureEofInsideUnknownValue.FLOAT", "d529616263"],
  ["PrematureEofInPackedFieldValue.FLOAT", "820203616263"],
  ["PrematureEofInPackedField.FLOAT", "820201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.INT64", "18"],
  ["PrematureEofInsideKnownNonRepeatedValue.INT64", "1880"],
  ["PrematureEofBeforeKnownRepeatedValue.INT64", "8802"],
  ["PrematureEofInsideKnownRepeatedValue.INT64", "880280"],
  ["PrematureEofBeforeUnknownValue.INT64", "d029"],
  ["PrematureEofInsideUnknownValue.INT64", "d02980"],
  ["PrematureEofInPackedFieldValue.INT64", "8a020180"],
  ["PrematureEofInPackedField.INT64", "8a0201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.UINT64", "20"],
  ["PrematureEofInsideKnownNonRepeatedValue.UINT64", "2080"],
  ["PrematureEofBeforeKnownRepeatedValue.UINT64", "9002"],
  ["PrematureEofInsideKnownRepeatedValue.UINT64", "900280"],
  ["PrematureEofBeforeUnknownValue.UINT64", "d029"],
  ["PrematureEofInsideUnknownValue.UINT64", "d02980"],
  ["PrematureEofInPackedFieldValue.UINT64", "92020180"],
  ["PrematureEofInPackedField.UINT64", "920201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.INT32", "28"],
  ["PrematureEofInsideKnownNonRepeatedValue.INT32", "2880"],
  ["PrematureEofBeforeKnownRepeatedValue.INT32", "9802"],
  ["PrematureEofInsideKnownRepeatedValue.INT32", "980280"],
  ["PrematureEofBeforeUnknownValue.INT32", "d029"],
  ["PrematureEofInsideUnknownValue.INT32", "d02980"],
  ["PrematureEofInPackedFieldValue.INT32", "9a020180"],
  ["PrematureEofInPackedField.INT32", "9a0201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.UINT32", "30"],
  ["PrematureEofInsideKnownNonRepeatedValue.UINT32", "3080"],
  ["PrematureEofBeforeKnownRepeatedValue.UINT32", "a002"],
  ["PrematureEofInsideKnownRepeatedValue.UINT32", "a00280"],
  ["PrematureEofBeforeUnknownValue.UINT32", "d029"],
  ["PrematureEofInsideUnknownValue.UINT32", "d02980"],
  ["PrematureEofInPackedFieldValue.UINT32", "a2020180"],
  ["PrematureEofInPackedField.UINT32", "a20201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.FIXED64", "39"],
  ["PrematureEofInsideKnownNonRepeatedValue.FIXED64", "3961626364656667"],
  ["PrematureEofBeforeKnownRepeatedValue.FIXED64", "a902"],
  ["PrematureEofInsideKnownRepeatedValue.FIXED64", "a90261626364656667"],
  ["PrematureEofBeforeUnknownValue.FIXED64", "d129"],
  ["PrematureEofInsideUnknownValue.FIXED64", "d12961626364656667"],
  ["PrematureEofInPackedFieldValue.FIXED64", "aa020761626364656667"],
  ["PrematureEofInPackedField.FIXED64", "aa0201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.FIXED32", "45"],
  ["PrematureEofInsideKnownNonRepeatedValue.FIXED32", "45616263"],
  ["PrematureEofBeforeKnownRepeatedValue.FIXED32", "b502"],
  ["PrematureEofInsideKnownRepeatedValue.FIXED32", "b502616263"],
  ["PrematureEofBeforeUnknownValue.FIXED32", "d529"],
  ["PrematureEofInsideUnknownValue.FIXED32", "d529616263"],
  ["PrematureEofInPackedFieldValue.FIXED32", "b20203616263"],
  ["PrematureEofInPackedField.FIXED32", "b20201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.SFIXED64", "49"],
  ["PrematureEofInsideKnownNonRepeatedValue.SFIXED64", "4961626364656667"],
  ["PrematureEofBeforeKnownRepeatedValue.SFIXED64", "b902"],
  ["PrematureEofInsideKnownRepeatedValue.SFIXED64", "b90261626364656667"],
  ["PrematureEofBeforeUnknownValue.SFIXED64", "d129"],
  ["PrematureEofInsideUnknownValue.SFIXED64", "d12961626364656667"],
  ["PrematureEofInPackedFieldValue.SFIXED64", "ba020761626364656667"],
  ["PrematureEofInPackedField.SFIXED64", "ba0201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.SFIXED32", "55"],
  ["PrematureEofInsideKnownNonRepeatedValue.SFIXED32", "55616263"],
  ["PrematureEofBeforeKnownRepeatedValue.SFIXED32", "c502"],
  ["PrematureEofInsideKnownRepeatedValue.SFIXED32", "c502616263"],
  ["PrematureEofBeforeUnknownValue.SFIXED32", "d529"],
  ["PrematureEofInsideUnknownValue.SFIXED32", "d529616263"],
  ["PrematureEofInPackedFieldValue.SFIXED32", "c20203616263"],
  ["PrematureEofInPackedField.SFIXED32", "c20201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.BOOL", "58"],
  ["PrematureEofInsideKnownNonRepeatedValue.BOOL", "5880"],
  ["PrematureEofBeforeKnownRepeatedValue.BOOL", "c802"],
  ["PrematureEofInsideKnownRepeatedValue.BOOL", "c80280"],
  ["PrematureEofBeforeUnknownValue.BOOL", "d029"],
  ["PrematureEofInsideUnknownValue.BOOL", "d02980"],
  ["PrematureEofInPackedFieldValue.BOOL", "ca020180"],
  ["PrematureEofInPackedField.BOOL", "ca0201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.SINT32", "60"],
  ["PrematureEofInsideKnownNonRepeatedValue.SINT32", "6080"],
  ["PrematureEofBeforeKnownRepeatedValue.SINT32", "d002"],
  ["PrematureEofInsideKnownRepeatedValue.SINT32", "d00280"],
  ["PrematureEofBeforeUnknownValue.SINT32", "d029"],
  ["PrematureEofInsideUnknownValue.SINT32", "d02980"],
  ["PrematureEofInPackedFieldValue.SINT32", "d2020180"],
  ["PrematureEofInPackedField.SINT32", "d20201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.SINT64", "68"],
  ["PrematureEofInsideKnownNonRepeatedValue.SINT64", "6880"],
  ["PrematureEofBeforeKnownRepeatedValue.SINT64", "d802"],
  ["PrematureEofInsideKnownRepeatedValue.SINT64", "d80280"],
  ["PrematureEofBeforeUnknownValue.SINT64", "d029"],
  ["PrematureEofInsideUnknownValue.SINT64", "d02980"],
  ["PrematureEofInPackedFieldValue.SINT64", "da020180"],
  ["PrematureEofInPackedField.SINT64", "da0201"],
  ["PrematureEofBeforeKnownNonRepeatedValue.STRING", "72"],
  ["PrematureEofInsideKnownNonRepeatedValue.STRING", "7280"],
  ["PrematureEofInDelimitedDataForKnownNonRepeatedValue.STRING", "7201"],
  ["PrematureEofBeforeKnownRepeatedValue.STRING", "e202"],
  ["PrematureEofInsideKnownRepeatedValue.STRING", "e20280"],
  ["PrematureEofInDelimitedDataForKnownRepeatedValue.STRING", "e20201"],
  ["PrematureEofBeforeUnknownValue.STRING", "d229"],
  ["PrematureEofInsideUnknownValue.STRING", "d22980"],
  ["PrematureEofInDelimitedDataForUnknownValue.STRING", "d22901"],
  ["PrematureEofBeforeKnownNonRepeatedValue.BYTES", "7a"],
  ["PrematureEofInsideKnownNonRepeatedValue.BYTES", "7a80"],
  ["PrematureEofInDelimitedDataForKnownNonRepeatedValue.BYTES", "7a01"],
  ["PrematureEofBeforeKnownRepeatedValue.BYTES", "ea02"],
  ["PrematureEofInsideKnownRepeatedValue.BYTES", "ea0280"],
  ["PrematureEofInDelimitedDataForKnownRepeatedValue.BYTES", "ea0201"],
  ["PrematureEofBeforeUnknownValue.BYTES", "d229"],
  ["PrematureEofInsideUnknownValue.BYTES", "d22980"],
  ["PrematureEofInDelimitedDataForUnknownValue.BYTES", "d22901"],
  ["PrematureEofBeforeKnownNonRepeatedValue.ENUM", "8001"],
  ["PrematureEofInsideKnownNonRepeatedValue.ENUM", "800180"],
  ["PrematureEofBeforeKnownRepeatedValue.ENUM", "f002"],
  ["PrematureEofInsideKnownRepeatedValue.ENUM", "f00280"],
  ["PrematureEofBeforeUnknownValue.ENUM", "d029"],
  ["PrematureEofInsideUnknownValue.ENUM", "d02980"],
  ["PrematureEofInPackedFieldValue.ENUM", "f2020180"],
  ["PrematureEofInPackedField.ENUM", "f20201"],
  ["PrematureEofInSubmessageValue.MESSAGE", "9201022880"],
  ["RejectInvalidUtf8.String", "7204a0b0c0d0"],
  ["IllegalZeroFieldNum_Case_0", "014445414442454546"],
  ["IllegalZeroFieldNum_Case_1", "020101"],
  ["IllegalZeroFieldNum_Case_2", "0304"],
  ["IllegalZeroFieldNum_Case_3", "0544454144"],
  ["UnmatchedEndGroup", "cc0c"],
  ["UnmatchedEndGroupUnknown", "944d"],
  ["UnmatchedEndGroupWrongType", "0c"],
  ["UnmatchedEndGroupNestedLen", "920102944d"],
  ["UnmatchedEndGroupNested", "cb0cd40ccc0c"],
  ["UnmatchedEndGroupWithData", "0c120b68656c6c6f20776f726c64"],
  ["UnmatchedStartGroup", "cb0c"],
  ["UnmatchedStartGroupUnknown", "934d"],
  ["UnmatchedStartGroupWrongType", "0b"],
  ["UnmatchedStartGroupNestedLen", "920102934d"],
  ["UnmatchedStartGroupNested", "cb0cd30ccc0c"],
  ["UnmatchedStartGroupWithData", "0b120b68656c6c6f20776f726c64"],
  ["MismatchedGroupTags", "cb0c120b68656c6c6f20776f726c64d40c"],
  ["MismatchedNestedGroupTags", "cb0cd30c120b68656c6c6f20776f726c64dc0ccc0c"],
  ["UnknownWireType6_Field0_Version0", "0600"],
  ["UnknownWireType6_Field0_Version1", "0601"],
  ["UnknownWireType6_Field0_Version2", "0602"],
  ["UnknownWireType6_Field0_Version3", "0603"],
  ["UnknownWireType6_Field1_Version0", "0e00"],
  ["UnknownWireType6_Field1_Version1", "0e01"],
  ["UnknownWireType6_Field1_Version2", "0e02"],
  ["UnknownWireType6_Field1_Version3", "0e03"],
  ["UnknownWireType6_Field2_Version0", "1600"],
  ["UnknownWireType6_Field2_Version1", "1601"],
  ["UnknownWireType6_Field2_Version2", "1602"],
  ["UnknownWireType6_Field2_Version3", "1603"],
  ["UnknownWireType6_Field3_Version0", "1e00"],
  ["UnknownWireType6_Field3_Version1", "1e01"],
  ["UnknownWireType6_Field3_Version2", "1e02"],
  ["UnknownWireType6_Field3_Version3", "1e03"],
  ["UnknownWireType7_Field0_Version0", "0700"],
  ["UnknownWireType7_Field0_Version1", "0701"],
  ["UnknownWireType7_Field0_Version2", "0702"],
  ["UnknownWireType7_Field0_Version3", "0703"],
  ["UnknownWireType7_Field1_Version0", "0f00"],
  ["UnknownWireType7_Field1_Version1", "0f01"],
  ["UnknownWireType7_Field1_Version2", "0f02"],
  ["UnknownWireType7_Field1_Version3", "0f03"],
  ["UnknownWireType7_Field2_Version0", "1700"],
  ["UnknownWireType7_Field2_Version1", "1701"],
  ["UnknownWireType7_Field2_Version2", "1702"],
  ["UnknownWireType7_Field2_Version3", "1703"],
  ["UnknownWireType7_Field3_Version0", "1f00"],
  ["UnknownWireType7_Field3_Version1", "1f01"],
  ["UnknownWireType7_Field3_Version2", "1f02"],
  ["UnknownWireType7_Field3_Version3", "1f03"],
];

/** The name of each case, the bytes that are read and those that the message has when it is written. */
const READ: readonly [name: string, bytes: string, written: string][] = [
  ["ValidDataScalar.DOUBLE[0]", "090000000000000000", ""],
  ["ValidDataScalar.DOUBLE[1]", "099a9999999999b93f", "099a9999999999b93f"],
  ["ValidDataScalar.DOUBLE[2]", "09ffffffffffffef7f", "09ffffffffffffef7f"],
  ["ValidDataScalar.DOUBLE[3]", "090000000000001000", "090000000000001000"],
  ["RepeatedScalarSelectsLast.DOUBLE", "090000000000000000099a9999999999b93f09ffffffffffffef7f090000000000001000", "090000000000001000"],
  ["ValidDataRepeated.DOUBLE.UnpackedInput.PackedOutput", "f9010000000000000000f9019a9999999999b93ff901ffffffffffffef7ff9010000000000001000", "fa012000000000000000009a9999999999b93fffffffffffffef7f0000000000001000"],
  ["ValidDataRepeated.DOUBLE.PackedInput.PackedOutput", "fa012000000000000000009a9999999999b93fffffffffffffef7f0000000000001000", "fa012000000000000000009a9999999999b93fffffffffffffef7f0000000000001000"],
  ["ValidDataRepeated.DOUBLE.UnpackedInput.UnpackedOutput", "e9030000000000000000e9039a9999999999b93fe903ffffffffffffef7fe9030000000000001000", "e9030000000000000000e9039a9999999999b93fe903ffffffffffffef7fe9030000000000001000"],
  ["ValidDataRepeated.DOUBLE.PackedInput.UnpackedOutput", "ea032000000000000000009a9999999999b93fffffffffffffef7f0000000000001000", "e9030000000000000000e9039a9999999999b93fe903ffffffffffffef7fe9030000000000001000"],
  ["ValidDataScalar.FLOAT[0]", "1500000000", ""],
  ["ValidDataScalar.FLOAT[1]", "15cdcccc3d", "15cdcccc3d"],
  ["ValidDataScalar.FLOAT[2]", "152d24aa03", "152d24aa03"],
  ["ValidDataScalar.FLOAT[3]", "15fdff7f7f", "15fdff7f7f"],
  ["ValidDataScalar.FLOAT[4]", "1500008000", "1500008000"],
  ["RepeatedScalarSelectsLast.FLOAT", "150000000015cdcccc3d152d24aa0315fdff7f7f1500008000", "1500008000"],
  ["ValidDataRepeated.FLOAT.UnpackedInput.PackedOutput", "8502000000008502cdcccc3d85022d24aa038502fdff7f7f850200008000", "82021400000000cdcccc3d2d24aa03fdff7f7f00008000"],
  ["ValidDataRepeated.FLOAT.PackedInput.PackedOutput", "82021400000000cdcccc3d2d24aa03fdff7f7f00008000", "82021400000000cdcccc3d2d24aa03fdff7f7f00008000"],
  ["ValidDataRepeated.FLOAT.UnpackedInput.UnpackedOutput", "f50300000000f503cdcccc3df5032d24aa03f503fdff7f7ff50300008000", "f50300000000f503cdcccc3df5032d24aa03f503fdff7f7ff50300008000"],
  ["ValidDataRepeated.FLOAT.PackedInput.UnpackedOutput", "f2031400000000cdcccc3d2d24aa03fdff7f7f00008000", "f50300000000f503cdcccc3df5032d24aa03f503fdff7f7ff50300008000"],
  ["ValidDataScalar.INT64[0]", "1800", ""],
  ["ValidDataScalar.INT64[1]", "18b960", "18b960"],
  ["ValidDataScalar.INT64[2]", "18ffffffffffffffff7f", "18ffffffffffffffff7f"],
  ["ValidDataScalar.INT64[3]", "1880808080808080808001", "1880808080808080808001"],
  ["RepeatedScalarSelectsLast.INT64", "180018b96018ffffffffffffffff7f1880808080808080808001", "1880808080808080808001"],
  ["ValidDataRepeated.INT64.UnpackedInput.PackedOutput", "8802008802b9608802ffffffffffffffff7f880280808080808080808001", "8a021600b960ffffffffffffffff7f80808080808080808001"],
  ["ValidDataRepeated.INT64.PackedInput.PackedOutput", "8a021600b960ffffffffffffffff7f80808080808080808001", "8a021600b960ffffffffffffffff7f80808080808080808001"],
  ["ValidDataRepeated.INT64.UnpackedInput.UnpackedOutput", "f80300f803b960f803ffffffffffffffff7ff80380808080808080808001", "f80300f803b960f803ffffffffffffffff7ff80380808080808080808001"],
  ["ValidDataRepeated.INT64.PackedInput.UnpackedOutput", "fa031600b960ffffffffffffffff7f80808080808080808001", "f80300f803b960f803ffffffffffffffff7ff80380808080808080808001"],
  ["ValidDataScalar.UINT64[0]", "2000", ""],
  ["ValidDataScalar.UINT64[1]", "20b960", "20b960"],
  ["ValidDataScalar.UINT64[2]", "20ffffffffffffffffff01", "20ffffffffffffffffff01"],
  ["RepeatedScalarSelectsLast.UINT64", "200020b96020ffffffffffffffffff01", "20ffffffffffffffffff01"],
  ["ValidDataRepeated.UINT64.UnpackedInput.PackedOutput", "9002009002b9609002ffffffffffffffffff01", "92020d00b960ffffffffffffffffff01"],
  ["ValidDataRepeated.UINT64.PackedInput.PackedOutput", "92020d00b960ffffffffffffffffff01", "92020d00b960ffffffffffffffffff01"],
  ["ValidDataRepeated.UINT64.UnpackedInput.UnpackedOutput", "8004008004b9608004ffffffffffffffffff01", "8004008004b9608004ffffffffffffffffff01"],
  ["ValidDataRepeated.UINT64.PackedInput.UnpackedOutput", "82040d00b960ffffffffffffffffff01", "8004008004b9608004ffffffffffffffffff01"],
  ["ValidDataScalar.INT32[0]", "2800", ""],
  ["ValidDataScalar.INT32[1]", "28b960", "28b960"],
  ["ValidDataScalar.INT32[2]", "28b9e08000", "28b960"],
  ["ValidDataScalar.INT32[3]", "28b9e080808080808000", "28b960"],
  ["ValidDataScalar.INT32[4]", "28ffffffff07", "28ffffffff07"],
  ["ValidDataScalar.INT32[5]", "2880808080f8ffffffff01", "2880808080f8ffffffff01"],
  ["ValidDataScalar.INT32[6]", "288080808020", ""],
  ["ValidDataScalar.INT32[7]", "28ffffffff1f", "28ffffffffffffffffff01"],
  ["ValidDataScalar.INT32[8]", "28ffffffffffffffff7f", "28ffffffffffffffffff01"],
  ["ValidDataScalar.INT32[9]", "2881808080808080808001", "2801"],
  ["RepeatedScalarSelectsLast.INT32", "280028b96028b9e0800028b9e08080808080800028ffffffff072880808080f8ffffffff0128808080802028ffffffff1f28ffffffffffffffff7f2881808080808080808001", "2801"],
  ["ValidDataRepeated.INT32.UnpackedInput.PackedOutput", "9802009802b9609802b9e080009802b9e0808080808080009802ffffffff07980280808080f8ffffffff01980280808080209802ffffffff1f9802ffffffffffffffff7f980281808080808080808001", "9a022c00b960b960b960ffffffff0780808080f8ffffffff0100ffffffffffffffffff01ffffffffffffffffff0101"],
  ["ValidDataRepeated.INT32.PackedInput.PackedOutput", "9a023c00b960b9e08000b9e080808080808000ffffffff0780808080f8ffffffff018080808020ffffffff1fffffffffffffffff7f81808080808080808001", "9a022c00b960b960b960ffffffff0780808080f8ffffffff0100ffffffffffffffffff01ffffffffffffffffff0101"],
  ["ValidDataRepeated.INT32.UnpackedInput.UnpackedOutput", "8804008804b9608804b9e080008804b9e0808080808080008804ffffffff07880480808080f8ffffffff01880480808080208804ffffffff1f8804ffffffffffffffff7f880481808080808080808001", "8804008804b9608804b9608804b9608804ffffffff07880480808080f8ffffffff018804008804ffffffffffffffffff018804ffffffffffffffffff01880401"],
  ["ValidDataRepeated.INT32.PackedInput.UnpackedOutput", "8a043c00b960b9e08000b9e080808080808000ffffffff0780808080f8ffffffff018080808020ffffffff1fffffffffffffffff7f81808080808080808001", "8804008804b9608804b9608804b9608804ffffffff07880480808080f8ffffffff018804008804ffffffffffffffffff018804ffffffffffffffffff01880401"],
  ["ValidDataScalar.UINT32[0]", "3000", ""],
  ["ValidDataScalar.UINT32[1]", "30b960", "30b960"],
  ["ValidDataScalar.UINT32[2]", "30b9e08000", "30b960"],
  ["ValidDataScalar.UINT32[3]", "30b9e080808080808000", "30b960"],
  ["ValidDataScalar.UINT32[4]", "30ffffffff0f", "30ffffffff0f"],
  ["ValidDataScalar.UINT32[5]", "308080808020", ""],
  ["ValidDataScalar.UINT32[6]", "308180808020", "3001"],
  ["ValidDataScalar.UINT32[7]", "30ffffffff1f", "30ffffffff0f"],
  ["ValidDataScalar.UINT32[8]", "30ffffffffffffffff7f", "30ffffffff0f"],
  ["ValidDataScalar.UINT32[9]", "3081808080808080808001", "3001"],
  ["RepeatedScalarSelectsLast.UINT32", "300030b96030b9e0800030b9e08080808080800030ffffffff0f30808080802030818080802030ffffffff1f30ffffffffffffffff7f3081808080808080808001", "3001"],
  ["ValidDataRepeated.UINT32.UnpackedInput.PackedOutput", "a00200a002b960a002b9e08000a002b9e080808080808000a002ffffffff0fa0028080808020a0028180808020a002ffffffff1fa002ffffffffffffffff7fa00281808080808080808001", "a2021900b960b960b960ffffffff0f0001ffffffff0fffffffff0f01"],
  ["ValidDataRepeated.UINT32.PackedInput.PackedOutput", "a2023700b960b9e08000b9e080808080808000ffffffff0f80808080208180808020ffffffff1fffffffffffffffff7f81808080808080808001", "a2021900b960b960b960ffffffff0f0001ffffffff0fffffffff0f01"],
  ["ValidDataRepeated.UINT32.UnpackedInput.UnpackedOutput", "9004009004b9609004b9e080009004b9e0808080808080009004ffffffff0f90048080808020900481808080209004ffffffff1f9004ffffffffffffffff7f900481808080808080808001", "9004009004b9609004b9609004b9609004ffffffff0f9004009004019004ffffffff0f9004ffffffff0f900401"],
  ["ValidDataRepeated.UINT32.PackedInput.UnpackedOutput", "92043700b960b9e08000b9e080808080808000ffffffff0f80808080208180808020ffffffff1fffffffffffffffff7f81808080808080808001", "9004009004b9609004b9609004b9609004ffffffff0f9004009004019004ffffffff0f9004ffffffff0f900401"],
  ["ValidDataScalar.FIXED64[0]", "390000000000000000", ""],
  ["ValidDataScalar.FIXED64[1]", "393930000000000000", "393930000000000000"],
  ["ValidDataScalar.FIXED64[2]", "39ffffffffffffffff", "39ffffffffffffffff"],
  ["RepeatedScalarSelectsLast.FIXED64", "39000000000000000039393000000000000039ffffffffffffffff", "39ffffffffffffffff"],
  ["ValidDataRepeated.FIXED64.UnpackedInput.PackedOutput", "a9020000000000000000a9023930000000000000a902ffffffffffffffff", "aa021800000000000000003930000000000000ffffffffffffffff"],
  ["ValidDataRepeated.FIXED64.PackedInput.PackedOutput", "aa021800000000000000003930000000000000ffffffffffffffff", "aa021800000000000000003930000000000000ffffffffffffffff"],
  ["ValidDataRepeated.FIXED64.UnpackedInput.UnpackedOutput", "99040000000000000000990439300000000000009904ffffffffffffffff", "99040000000000000000990439300000000000009904ffffffffffffffff"],
  ["ValidDataRepeated.FIXED64.PackedInput.UnpackedOutput", "9a041800000000000000003930000000000000ffffffffffffffff", "99040000000000000000990439300000000000009904ffffffffffffffff"],
  ["ValidDataScalar.FIXED32[0]", "4500000000", ""],
  ["ValidDataScalar.FIXED32[1]", "4539300000", "4539300000"],
  ["ValidDataScalar.FIXED32[2]", "45ffffffff", "45ffffffff"],
  ["RepeatedScalarSelectsLast.FIXED32", "4500000000453930000045ffffffff", "45ffffffff"],
  ["ValidDataRepeated.FIXED32.UnpackedInput.PackedOutput", "b50200000000b50239300000b502ffffffff", "b2020c0000000039300000ffffffff"],
  ["ValidDataRepeated.FIXED32.PackedInput.PackedOutput", "b2020c0000000039300000ffffffff", "b2020c0000000039300000ffffffff"],
  ["ValidDataRepeated.FIXED32.UnpackedInput.UnpackedOutput", "a50400000000a50439300000a504ffffffff", "a50400000000a50439300000a504ffffffff"],
  ["ValidDataRepeated.FIXED32.PackedInput.UnpackedOutput", "a2040c0000000039300000ffffffff", "a50400000000a50439300000a504ffffffff"],
  ["ValidDataScalar.SFIXED64[0]", "490000000000000000", ""],
  ["ValidDataScalar.SFIXED64[1]", "493930000000000000", "493930000000000000"],
  ["ValidDataScalar.SFIXED64[2]", "49ffffffffffffff7f", "49ffffffffffffff7f"],
  ["ValidDataScalar.SFIXED64[3]", "490000000000000080", "490000000000000080"],
  ["RepeatedScalarSelectsLast.SFIXED64", "49000000000000000049393000000000000049ffffffffffffff7f490000000000000080", "490000000000000080"],
  ["ValidDataRepeated.SFIXED64.UnpackedInput.PackedOutput", "b9020000000000000000b9023930000000000000b902ffffffffffffff7fb9020000000000000080", "ba022000000000000000003930000000000000ffffffffffffff7f0000000000000080"],
  ["ValidDataRepeated.SFIXED64.PackedInput.PackedOutput", "ba022000000000000000003930000000000000ffffffffffffff7f0000000000000080", "ba022000000000000000003930000000000000ffffffffffffff7f0000000000000080"],
  ["ValidDataRepeated.SFIXED64.UnpackedInput.UnpackedOutput", "a9040000000000000000a9043930000000000000a904ffffffffffffff7fa9040000000000000080", "a9040000000000000000a9043930000000000000a904ffffffffffffff7fa9040000000000000080"],
  ["ValidDataRepeated.SFIXED64.PackedInput.UnpackedOutput", "aa042000000000000000003930000000000000ffffffffffffff7f0000000000000080", "a9040000000000000000a9043930000000000000a904ffffffffffffff7fa9040000000000000080"],
  ["ValidDataScalar.SFIXED32[0]", "5500000000", ""],
  ["ValidDataScalar.SFIXED32[1]", "5539300000", "5539300000"],
  ["ValidDataScalar.SFIXED32[2]", "55ffffff7f", "55ffffff7f"],
  ["ValidDataScalar.SFIXED32[3]", "5500000080", "5500000080"],
  ["RepeatedScalarSelectsLast.SFIXED32", "5500000000553930000055ffffff7f5500000080", "5500000080"],
  ["ValidDataRepeated.SFIXED32.UnpackedInput.PackedOutput", "c50200000000c50239300000c502ffffff7fc50200000080", "c202100000000039300000ffffff7f00000080"],
  ["ValidDataRepeated.SFIXED32.PackedInput.PackedOutput", "c202100000000039300000ffffff7f00000080", "c202100000000039300000ffffff7f00000080"],
  ["ValidDataRepeated.SFIXED32.UnpackedInput.UnpackedOutput", "b50400000000b50439300000b504ffffff7fb50400000080", "b50400000000b50439300000b504ffffff7fb50400000080"],
  ["ValidDataRepeated.SFIXED32.PackedInput.UnpackedOutput", "b204100000000039300000ffffff7f00000080", "b50400000000b50439300000b504ffffff7fb50400000080"],
  ["ValidDataScalar.BOOL[0]", "5800", ""],
  ["ValidDataScalar.BOOL[1]", "5801", "5801"],
  ["ValidDataScalar.BOOL[2]", "58ffffffffffffffffff01", "5801"],
  ["ValidDataScalar.BOOL[3]", "58cec2f105", "5801"],
  ["ValidDataScalar.BOOL[4]", "588080808020", "5801"],
  ["ValidDataScalar.BOOL[5]", "58ffffffffffffffff7f", "5801"],
  ["ValidDataScalar.BOOL[6]", "5880808080808080808001", "5801"],
  ["RepeatedScalarSelectsLast.BOOL", "5800580158ffffffffffffffffff0158cec2f10558808080802058ffffffffffffffff7f5880808080808080808001", "5801"],
  ["ValidDataRepeated.BOOL.UnpackedInput.PackedOutput", "c80200c80201c802ffffffffffffffffff01c802cec2f105c8028080808020c802ffffffffffffffff7fc80280808080808080808001", "ca020700010101010101"],
  ["ValidDataRepeated.BOOL.PackedInput.PackedOutput", "ca02280001ffffffffffffffffff01cec2f1058080808020ffffffffffffffff7f80808080808080808001", "ca020700010101010101"],
  ["ValidDataRepeated.BOOL.UnpackedInput.UnpackedOutput", "b80400b80401b804ffffffffffffffffff01b804cec2f105b8048080808020b804ffffffffffffffff7fb80480808080808080808001", "b80400b80401b80401b80401b80401b80401b80401"],
  ["ValidDataRepeated.BOOL.PackedInput.UnpackedOutput", "ba04280001ffffffffffffffffff01cec2f1058080808020ffffffffffffffff7f80808080808080808001", "b80400b80401b80401b80401b80401b80401b80401"],
  ["ValidDataScalar.SINT32[0]", "6000", ""],
  ["ValidDataScalar.SINT32[1]", "60f2c001", "60f2c001"],
  ["ValidDataScalar.SINT32[2]", "60feffffff0f", "60feffffff0f"],
  ["ValidDataScalar.SINT32[3]", "60ffffffff0f", "60ffffffff0f"],
  ["ValidDataScalar.SINT32[4]", "608280808010", "6002"],
  ["RepeatedScalarSelectsLast.SINT32", "600060f2c00160feffffff0f60ffffffff0f608280808010", "6002"],
  ["ValidDataRepeated.SINT32.UnpackedInput.PackedOutput", "d00200d002f2c001d002feffffff0fd002ffffffff0fd0028280808010", "d2020f00f2c001feffffff0fffffffff0f02"],
  ["ValidDataRepeated.SINT32.PackedInput.PackedOutput", "d2021300f2c001feffffff0fffffffff0f8280808010", "d2020f00f2c001feffffff0fffffffff0f02"],
  ["ValidDataRepeated.SINT32.UnpackedInput.UnpackedOutput", "c00400c004f2c001c004feffffff0fc004ffffffff0fc0048280808010", "c00400c004f2c001c004feffffff0fc004ffffffff0fc00402"],
  ["ValidDataRepeated.SINT32.PackedInput.UnpackedOutput", "c2041300f2c001feffffff0fffffffff0f8280808010", "c00400c004f2c001c004feffffff0fc004ffffffff0fc00402"],
  ["ValidDataScalar.SINT64[0]", "6800", ""],
  ["ValidDataScalar.SINT64[1]", "68f2c001", "68f2c001"],
  ["ValidDataScalar.SINT64[2]", "68feffffffffffffffff01", "68feffffffffffffffff01"],
  ["ValidDataScalar.SINT64[3]", "68ffffffffffffffffff01", "68ffffffffffffffffff01"],
  ["RepeatedScalarSelectsLast.SINT64", "680068f2c00168feffffffffffffffff0168ffffffffffffffffff01", "68ffffffffffffffffff01"],
  ["ValidDataRepeated.SINT64.UnpackedInput.PackedOutput", "d80200d802f2c001d802feffffffffffffffff01d802ffffffffffffffffff01", "da021800f2c001feffffffffffffffff01ffffffffffffffffff01"],
  ["ValidDataRepeated.SINT64.PackedInput.PackedOutput", "da021800f2c001feffffffffffffffff01ffffffffffffffffff01", "da021800f2c001feffffffffffffffff01ffffffffffffffffff01"],
  ["ValidDataRepeated.SINT64.UnpackedInput.UnpackedOutput", "c80400c804f2c001c804feffffffffffffffff01c804ffffffffffffffffff01", "c80400c804f2c001c804feffffffffffffffff01c804ffffffffffffffffff01"],
  ["ValidDataRepeated.SINT64.PackedInput.UnpackedOutput", "ca041800f2c001feffffffffffffffff01ffffffffffffffffff01", "c80400c804f2c001c804feffffffffffffffff01c804ffffffffffffffffff01"],
  ["ValidDataScalar.STRING[0]", "7200", ""],
  ["ValidDataScalar.STRING[1]", "720c48656c6c6f20776f726c6421", "720c48656c6c6f20776f726c6421"],
  ["ValidDataScalar.STRING[2]", "720b27223f5c07080c0a0d090b", "720b27223f5c07080c0a0d090b"],
  ["ValidDataScalar.STRING[3]", "7206e8b0b7e6ad8c", "7206e8b0b7e6ad8c"],
  ["ValidDataScalar.STRING[4]", "7206e8b0b7e6ad8c", "7206e8b0b7e6ad8c"],
  ["ValidDataScalar.STRING[5]", "7204f09f9881", "7204f09f9881"],
  ["RepeatedScalarSelectsLast.STRING", "7200720c48656c6c6f20776f726c6421720b27223f5c07080c0a0d090b7206e8b0b7e6ad8c7206e8b0b7e6ad8c7204f09f9881", "7204f09f9881"],
  ["ValidDataRepeated.STRING", "e20200e2020c48656c6c6f20776f726c6421e2020b27223f5c07080c0a0d090be20206e8b0b7e6ad8ce20206e8b0b7e6ad8ce20204f09f9881", "e20200e2020c48656c6c6f20776f726c6421e2020b27223f5c07080c0a0d090be20206e8b0b7e6ad8ce20206e8b0b7e6ad8ce20204f09f9881"],
  ["ValidDataScalar.BYTES[0]", "7a00", ""],
  ["ValidDataScalar.BYTES[1]", "7a0c48656c6c6f20776f726c6421", "7a0c48656c6c6f20776f726c6421"],
  ["ValidDataScalar.BYTES[2]", "7a020102", "7a020102"],
  ["ValidDataScalar.BYTES[3]", "7a01fb", "7a01fb"],
  ["RepeatedScalarSelectsLast.BYTES", "7a007a0c48656c6c6f20776f726c64217a0201027a01fb", "7a01fb"],
  ["ValidDataRepeated.BYTES", "ea0200ea020c48656c6c6f20776f726c6421ea02020102ea0201fb", "ea0200ea020c48656c6c6f20776f726c6421ea02020102ea0201fb"],
  ["ValidDataScalar.ENUM[0]", "800100", ""],
  ["ValidDataScalar.ENUM[1]", "800101", "800101"],
  ["ValidDataScalar.ENUM[2]", "800102", "800102"],
  ["ValidDataScalar.ENUM[3]", "8001ffffffffffffffffff01", "8001ffffffffffffffffff01"],
  ["ValidDataScalar.ENUM[4]", "8001ffffffffffffffff7f", "8001ffffffffffffffffff01"],
  ["ValidDataScalar.ENUM[5]", "800181808080808080808001", "800101"],
  ["RepeatedScalarSelectsLast.ENUM", "8001008001018001028001ffffffffffffffffff018001ffffffffffffffff7f800181808080808080808001", "800101"],
  ["ValidDataRepeated.ENUM.UnpackedInput.PackedOutput", "f00200f00201f00202f002ffffffffffffffffff01f002ffffffffffffffff7ff00281808080808080808001", "f20218000102ffffffffffffffffff01ffffffffffffffffff0101"],
  ["ValidDataRepeated.ENUM.PackedInput.PackedOutput", "f20220000102ffffffffffffffffff01ffffffffffffffff7f81808080808080808001", "f20218000102ffffffffffffffffff01ffffffffffffffffff0101"],
  ["ValidDataRepeated.ENUM.UnpackedInput.UnpackedOutput", "e00400e00401e00402e004ffffffffffffffffff01e004ffffffffffffffff7fe00481808080808080808001", "e00400e00401e00402e004ffffffffffffffffff01e004ffffffffffffffffff01e00401"],
  ["ValidDataRepeated.ENUM.PackedInput.UnpackedOutput", "e20420000102ffffffffffffffffff01ffffffffffffffff7f81808080808080808001", "e00400e00401e00402e004ffffffffffffffffff01e004ffffffffffffffffff01e00401"],
  ["UnknownVarint", "a81f01", "a81f01"],
  ["UnknownOrdering", "d22903616263d0297bd22903646566d029c803", "d22903616263d0297bd22903646566d029c803"],
];

function rewritten(bytes: string): string {
  try {
    return protobuf.encode(messages, protobuf.decode(messages, hex.decode(bytes))).toHex();
  } catch (error) {
    return error instanceof SyntaxError ? "refused" : `${error}`;
  }
}

export function run(): string {
  const cases = [...REFUSED.map(([name, bytes]) => [name, bytes, "refused"] as const), ...READ];
  const wrong = cases.flatMap(([name, bytes, expected]) => {
    const found = rewritten(bytes);
    return found === expected ? [] : [`${name}: ${found}, not ${expected}`];
  });
  return [`${REFUSED.length} refused, ${READ.length} read`, ...wrong].join("\n");
}
