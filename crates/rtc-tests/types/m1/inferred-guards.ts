// A function that returns the value of a test has the predicate that the test gives: when what it leaves where it does
// not hold is nothing of the type that it leaves where it holds.
type Named = { name: string };
type Counted = { count: number };
type Maybe = { name: string; count?: number };
type Circle = { kind: "circle"; r: number };
type Square = { kind: "square"; side: number };
type Good = { ok: true; value: string };
type Bad = { ok: false; error: string };
type Alone = { ok?: undefined; name: string };
class Dog { name = "Rex"; bark(): string { return this.name; } }
class Cat { lives = 9; purr(): number { return this.lives; } }
type Box<T> = { held: T };
interface Thin { narrow: number }
interface Wide extends Thin { wide: string }
enum Key { A = "a" }
enum Level { Low, High }
function isDog(pet: Dog | Cat): pet is Dog { return pet instanceof Dog; }

const in_: (v: Named | Counted) => v is Counted =
  (v: Named | Counted) => "count" in v;
const in_three_: (v: Named | Counted | Circle) => v is Counted =
  (v: Named | Counted | Circle) => "count" in v;
const in_two_have_: (v: Counted | Square | (Counted & Named)) => v is Counted | (Counted & Named) =
  (v: Counted | Square | (Counted & Named)) => "count" in v;
const in_alone_: (v: Named) => v is Named & Record<"count", unknown> =
  (v: Named) => "count" in v;
const in_class_: (v: Dog | Cat) => v is Dog =
  (v: Dog | Cat) => "bark" in v;
const in_and_: (v: Named | Counted | null) => v is Counted =
  (v: Named | Counted | null) => v !== null && "count" in v;
const in_or_: (v: Circle | Square | Named) => v is Circle | Square =
  (v: Circle | Square | Named) => "r" in v || "side" in v;
const in_object_: (v: object) => v is object & Record<"count", unknown> =
  (v: object) => "count" in v;
const in_block_: (v: Named | Counted) => v is Counted =
  (v: Named | Counted) => { return "count" in v; };
const typeof_string_: (v: string | number) => v is string =
  (v: string | number) => typeof v === "string";
const typeof_not_: (v: string | number | null) => v is number | null =
  (v: string | number | null) => typeof v !== "string";
const typeof_object_: (v: string | Named | null) => v is Named | null =
  (v: string | Named | null) => typeof v === "object";
const typeof_object_there_: (v: string | Named | null) => v is Named =
  (v: string | Named | null) => typeof v === "object" && v !== null;
const typeof_function_: (v: string | (() => void)) => v is () => void =
  (v: string | (() => void)) => typeof v === "function";
const typeof_undefined_: (v: string | undefined) => v is string =
  (v: string | undefined) => typeof v !== "undefined";
const typeof_unknown_: (v: unknown) => v is string =
  (v: unknown) => typeof v === "string";
const typeof_bigint_: (v: bigint | number) => v is bigint =
  (v: bigint | number) => typeof v === "bigint";
const typeof_either_: (v: unknown) => v is string | number =
  (v: unknown) => typeof v === "string" || typeof v === "number";
const undefined_: (v: string | undefined) => v is string =
  (v: string | undefined) => v !== undefined;
const undefined_is_: (v: string | undefined) => v is undefined =
  (v: string | undefined) => v === undefined;
const undefined_left_: (v: string | undefined) => v is string =
  (v: string | undefined) => undefined !== v;
const null_: (v: string | null) => v is string =
  (v: string | null) => v !== null;
const nullish_: (v: string | null | undefined) => v is string =
  (v: string | null | undefined) => v != null;
const nullish_is_: (v: string | null | undefined) => v is null | undefined =
  (v: string | null | undefined) => v == null;
const nullish_both_: (v: string | null | undefined) => v is string =
  (v: string | null | undefined) => v !== null && v !== undefined;
const truthy_object_: (v: Dog | null) => v is Dog =
  (v: Dog | null) => !!v;
const falsy_: (v: Dog | null) => v is null =
  (v: Dog | null) => !v;
const instanceof_: (v: Dog | Cat) => v is Dog =
  (v: Dog | Cat) => v instanceof Dog;
const instanceof_unknown_: (v: unknown) => v is Dog =
  (v: unknown) => v instanceof Dog;
const instanceof_date_: (v: Date | string) => v is Date =
  (v: Date | string) => v instanceof Date;
const literal_: (v: "a" | "b" | "c") => v is "a" =
  (v: "a" | "b" | "c") => v === "a";
const literal_not_: (v: "a" | "b" | "c") => v is "b" | "c" =
  (v: "a" | "b" | "c") => v !== "a";
const literal_two_: (v: "a" | "b" | "c") => v is "a" | "b" =
  (v: "a" | "b" | "c") => v === "a" || v === "b";
const literal_wide_: (v: string) => v is "a" =
  (v: string) => v === "a";
const literal_number_: (v: 1 | 2 | 3) => v is 1 =
  (v: 1 | 2 | 3) => v === 1;
const literal_true_: (v: true | string) => v is true =
  (v: true | string) => v === true;
const literal_boolean_text_: (v: boolean | string) => v is true =
  (v: boolean | string) => v === true;
const literal_enum_: (v: Level) => v is Level.Low =
  (v: Level) => v === Level.Low;
const literal_and_wide_: (v: "a" | number) => v is "a" =
  (v: "a" | number) => v === "a";
const tag_: (v: Circle | Square) => v is Circle =
  (v: Circle | Square) => v.kind === "circle";
const tag_not_: (v: Circle | Square) => v is Square =
  (v: Circle | Square) => v.kind !== "circle";
const tag_index_: (v: Circle | Square) => v is Circle =
  (v: Circle | Square) => v["kind"] === "circle";
const tag_true_: (v: Good | Bad) => v is Good =
  (v: Good | Bad) => v.ok;
const tag_true_is_: (v: Good | Bad) => v is Good =
  (v: Good | Bad) => v.ok === true;
const tag_false_: (v: Good | Bad) => v is Bad =
  (v: Good | Bad) => !v.ok;
const tag_chain_: (v: Circle | Square | undefined) => v is Circle =
  (v: Circle | Square | undefined) => v?.kind === "circle";
const tag_undefined_: (v: Good | Alone) => v is Good =
  (v: Good | Alone) => v.ok !== undefined;
const array_: (v: string | string[]) => v is string[] =
  (v: string | string[]) => Array.isArray(v);
const called_: (v: Dog | Cat) => v is Dog =
  (v: Dog | Cat) => isDog(v);
const constant_: (v: string | number) => v is string =
  (v: string | number) => { const is = typeof v === "string"; return is; };
const throws_: (v: string | number | null) => v is string =
  (v: string | number | null) => { if (v === null) throw new Error("no"); return typeof v === "string"; };
const second_: (n: number, v: Named | Counted) => v is Counted =
  (n: number, v: Named | Counted) => "count" in v;
const optional_: (v?: string) => v is string =
  (v?: string) => v !== undefined;
const default_: (v?: string | null) => v is string =
  (v: string | null = "a") => v !== null;
const tuple_: (v: [string] | [string, number]) => v is [string, number] =
  (v: [string] | [string, number]) => v.length === 2;
const satisfies_: (v: string | null) => v is string =
  (v: string | null) => (v !== null) satisfies boolean;
const in_number_: (v: { 0: string; } | Named) => v is { 0: string; } =
  (v: { 0: string } | Named) => 0 in v;
const in_const_: (v: Named | Counted) => v is Counted =
  (v: Named | Counted) => { const key = "count"; return key in v; };
const in_type_parameter_: <T extends Named | Counted>(v: T) => v is T & Record<"count", unknown> =
  <T extends Named | Counted>(v: T) => "count" in v;
const in_method_text_: (v: string[] | Named) => v is string[] =
  (v: string[] | Named) => "length" in v;
const in_two_keys_: (v: Named | Counted | Square) => v is Counted | Square =
  (v: Named | Counted | Square) => "count" in v || "side" in v;
const in_then_typeof_: (v: string | Named | Counted) => v is Counted =
  (v: string | Named | Counted) => typeof v === "object" && "count" in v;
const in_unknown_: (v: unknown) => v is object & Record<"count", unknown> =
  (v: unknown) => typeof v === "object" && v !== null && "count" in v;
const in_and_both_: (v: Named | Counted | (Named & Counted)) => v is Named & Counted =
  (v: Named | Counted | (Named & Counted)) => "count" in v && "name" in v;
const truthy_literal_: (v: "" | "a") => v is "a" =
  (v: "" | "a") => !!v;
const truthy_number_: (v: 0 | 1 | null) => v is 1 =
  (v: 0 | 1 | null) => !!v;
const truthy_boolean_text_: (v: false | "a") => v is "a" =
  (v: false | "a") => !!v;
const truthy_tuple_: (v: [number] | undefined) => v is [number] =
  (v: [number] | undefined) => !!v;
const truthy_function_: (v: (() => void) | undefined) => v is () => void =
  (v: (() => void) | undefined) => !!v;
const literal_not_two_: (v: "a" | "b" | "c") => v is "c" =
  (v: "a" | "b" | "c") => v !== "a" && v !== "b";
const literal_not_enum_: (v: Level) => v is Level.High =
  (v: Level) => v !== Level.Low;
const literal_not_number_: (v: 1 | 2 | 3) => v is 2 | 3 =
  (v: 1 | 2 | 3) => v !== 1;
const literal_not_true_: (v: true | string) => v is string =
  (v: true | string) => v !== true;
const literal_not_text_: (v: "a" | number) => v is number =
  (v: "a" | number) => v !== "a";
const literal_not_object_: (v: "a" | Named) => v is Named =
  (v: "a" | Named) => v !== "a";
const literal_other_: (v: "a" | "b", w: "a") => v is "a" =
  (v: "a" | "b", w: "a") => v === w;
const literal_const_: (v: "a" | "b" | "c") => v is "b" | "c" =
  (v: "a" | "b" | "c") => { const a = "a"; return v !== a; };
const tag_not_true_: (v: Good | Bad) => v is Bad =
  (v: Good | Bad) => v.ok !== true;
const tag_two_: (v: Circle | Square | { kind: "none"; }) => v is Circle | Square =
  (v: Circle | Square | { kind: "none" }) => v.kind === "circle" || v.kind === "square";
const tag_not_two_: (v: Circle | Square | { kind: "none"; }) => v is { kind: "none"; } =
  (v: Circle | Square | { kind: "none" }) => v.kind !== "circle" && v.kind !== "square";
const tag_truthy_both_: (v: Good | Alone) => v is Good =
  (v: Good | Alone) => !!v.ok;
const tag_truthy_object_: (v: { at: Dog; } | { at: null; }) => v is { at: Dog; } =
  (v: { at: Dog } | { at: null }) => !!v.at;
const tag_chain_truthy_: (v: Good | Bad | undefined) => v is Good =
  (v: Good | Bad | undefined) => !!v?.ok;
const tag_null_: (v: { at: Dog; } | { at: null; }) => v is { at: Dog; } =
  (v: { at: Dog } | { at: null }) => v.at !== null;
const void_0_: (v: string | undefined) => v is string =
  (v: string | undefined) => v !== void 0;
const both_ways_: (v: string | undefined) => v is string =
  (v: string | undefined) => (v === undefined) === false;
const not_equal_true_: (v: string | number) => v is string =
  (v: string | number) => (typeof v === "string") === true;
const this_free_: (v: string | undefined) => v is string =
  function (v: string | undefined) { return v !== undefined; };
const truthy_map_: (v: Map<string, number> | null) => v is Map<string, number> =
  (v: Map<string, number> | null) => !!v;
const truthy_promise_list_: (v: readonly string[] | undefined) => v is readonly string[] =
  (v: readonly string[] | undefined) => !!v;
const truthy_symbol_: (v: symbol | undefined) => v is symbol =
  (v: symbol | undefined) => !!v;
const truthy_enum_: (v: Level) => v is Level.High =
  (v: Level) => !!v;
const truthy_weak_: (v: { a?: number; } | null) => v is { a?: number; } =
  (v: { a?: number } | null) => !!v;
const in_generic_: (v: Box<string> | Named) => v is Box<string> =
  (v: Box<string> | Named) => "held" in v;
const in_map_: (v: Map<string, number> | Named) => v is Map<string, number> =
  (v: Map<string, number> | Named) => "size" in v;
const in_interface_: (v: Wide | Named) => v is Wide =
  (v: Wide | Named) => "wide" in v;
const in_inherited_: (v: Wide | Named) => v is Wide =
  (v: Wide | Named) => "narrow" in v;
const in_enum_key_: (v: { a: 1; } | Named) => v is { a: 1; } =
  (v: { a: 1 } | Named) => Key.A in v;

// These have none.
const in_optional_: (v: Maybe | Circle) => v is Maybe =
  (v: Maybe | Circle) => "count" in v;
const in_own_: (v: Named) => v is Named =
  (v: Named) => "name" in v;
const truthy_text_: (v: string | null) => v is string =
  (v: string | null) => !!v;
const part_: (v: string | number) => v is string =
  (v: string | number) => typeof v === "string" && v.length > 1;
const early_: (v: string | null) => v is string =
  (v: string | null) => { if (v === null) return false; return true; };
const assigned_: (v: string | null) => v is string =
  (v: string | null) => { v = "a"; return v !== null; };
const as_: (v: string | null) => v is string =
  (v: string | null) => (v !== null) as boolean;
const in_then_value_: (v: Named | Counted) => v is Counted =
  (v: Named | Counted) => "count" in v && v.count === 1;
const truthy_empty_: (v: {} | null) => v is {} =
  (v: {} | null) => !!v;
const tag_nested_: (v: { is: Circle; } | { is: Square; }) => v is { is: Circle } =
  (v: { is: Circle } | { is: Square }) => v.is.kind === "circle";
const constructor_: (v: Dog | Cat) => v is Dog =
  (v: Dog | Cat) => v.constructor === Dog;
const same_shape_: (v: { a: string; } | { a: string; b?: number; }) => v is { a: string; b?: number } =
  (v: { a: string } | { a: string; b?: number }) => "b" in v;
const optional_and_: (v?: Dog | null) => v is Dog =
  (v?: Dog | null) => v != null && v.name !== undefined;
const tag_single_: (v: Dog | null) => v is Dog =
  (v: Dog | null) => v !== null && v.name !== "Rex";
const tag_single_chain_: (v: Dog | undefined) => v is Dog =
  (v: Dog | undefined) => v?.name !== undefined;
export {
  in_, in_three_, in_two_have_, in_alone_, in_class_, in_and_, in_or_, in_object_, in_block_, typeof_string_,
  typeof_not_, typeof_object_, typeof_object_there_, typeof_function_, typeof_undefined_, typeof_unknown_,
  typeof_bigint_, typeof_either_, undefined_, undefined_is_, undefined_left_, null_, nullish_, nullish_is_,
  nullish_both_, truthy_object_, falsy_, instanceof_, instanceof_unknown_, instanceof_date_, literal_, literal_not_,
  literal_two_, literal_wide_, literal_number_, literal_true_, literal_boolean_text_, literal_enum_,
  literal_and_wide_, tag_, tag_not_, tag_index_, tag_true_, tag_true_is_, tag_false_, tag_chain_, tag_undefined_,
  array_, called_, constant_, throws_, second_, optional_, default_, tuple_, satisfies_, in_number_, in_const_,
  in_type_parameter_, in_method_text_, in_two_keys_, in_then_typeof_, in_unknown_, in_and_both_, truthy_literal_,
  truthy_number_, truthy_boolean_text_, truthy_tuple_, truthy_function_, literal_not_two_, literal_not_enum_,
  literal_not_number_, literal_not_true_, literal_not_text_, literal_not_object_, literal_other_, literal_const_,
  tag_not_true_, tag_two_, tag_not_two_, tag_truthy_both_, tag_truthy_object_, tag_chain_truthy_, tag_null_, void_0_,
  both_ways_, not_equal_true_, this_free_, truthy_map_, truthy_promise_list_, truthy_symbol_, truthy_enum_,
  truthy_weak_, in_generic_, in_map_, in_interface_, in_inherited_, in_enum_key_, in_optional_, in_own_, truthy_text_,
  part_, early_, assigned_, as_, in_then_value_, truthy_empty_, tag_nested_, constructor_, same_shape_, optional_and_,
  tag_single_, tag_single_chain_,
};
