# Tasks: 010 ABI and value representation

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, layouts (P1)

- [x] T001 [US1] `crates/rtc-codegen-harness/tests/layouts/`: one generated function per row of `contracts/layouts.md` that compiled code can make, from TypeScript or from the IR for the types TypeScript cannot write yet, read from Rust; fail first (FR-001 to FR-009, FR-012)
- [x] T002 [US1] `crates/rt-gc/src/header.rs`, re-exported by `rt-abi` (D-061): object header bits (FR-001)
- [x] T003 [US1] `crates/rt-abi/src/layouts.rs` and the shared rule in `crates/rtc-analysis/src/layout.rs`, compared in `crates/rtc-analysis/tests/layout.rs`: field order and alignment (FR-002)
- [x] T004 [US1] nullable pointers with `null` and `undefined` sentinels; tagged small optionals (FR-003)
- [x] T005 [US1] `crates/rt-abi/src/layouts.rs`: discriminated and general unions (FR-004)
- [x] T006 [US1] `crates/rt-abi/src/array.rs`: header, buffer, growth (FR-005)
- [x] T007 [US1] `crates/rt-abi/src/layouts.rs`: closures and vtable pointers (FR-007, FR-008)
- [x] T008 [US1] `crates/rt-abi/src/promise.rs` layout (FR-009)
- [x] T009 [P] [US1] `crates/rt-abi/tests/bigint.rs` first, then `crates/rt-abi/src/bigint.rs`: inline 62-bit values, limb arrays, arithmetic, bitwise operators, `BigInt.asIntN`, `BigInt.asUintN`, `toString(radix)` (FR-012)
- [x] T010 [P] [US1] `crates/rt-abi/src/decimal.rs` representation (arithmetic in 022) (FR-013)
- [ ] T011 [US1] M1, once 019 exists: `crates/rt-abi/src/layouts.rs`: strings and language-core collections layout wiring with 004 and 019 (FR-006)

## Phase 2: story 2, runtime functions (P1)

Each entry point of T014 to T017 gets its unit test in `crates/rt-abi/tests/entry_points/` before its body.

- [x] T012 [US2] `crates/rt-abi/tests/symbols.rs`: exported symbols equal the contract list (SC-002)
- [x] T013 [US2] `crates/rt-gc/src/core_ctx.rs`, re-exported by `rt-abi` (D-061): `RT_CORE` initial-exec thread-local and its fields (FR-010)
- [x] T014 [US2] `alloc.rs`: `rt_alloc_heap`, `rt_alloc_arena`, `rt_alloc_beside`, `rt_alloc_array`, `rt_array_grow`, `rt_write_barrier` wired to 011 (FR-011)
- [x] T015 [US2] string and number entry points: `rt_string_from_utf8`, `rt_string_concat`, `rt_string_compare`, `rt_string_utf16_index`, `rt_number_to_string`, `rt_string_to_number`, `rt_number_remainder`, `rt_number_power`, `rt_number_to_int32`; `rt_bigint_binary`, `rt_bigint_unary`, `rt_bigint_compare`, `rt_bigint_to_string` (FR-011, FR-012)
- [x] T016 [US2] exception and failure entry points: `rt_throw`, `rt_catch`, `rt_personality`, `rt_error_capture`, `rt_error_suppress`, `rt_error_stack`, `rt_error_stack_limit`, `rt_error_set_stack_limit`, `rt_checked_cast_fail`, `rt_null_assertion_fail`, `rt_overflow_fail`, `rt_stack_check`, `rt_div_zero_fail`, `rt_index_gap_fail`, `rt_tdz_fail`, `rt_arena_violation` (FR-011)
- [ ] T017 [US2] scheduling entry points: `rt_need_preempt`, `rt_preempt_yield`, `rt_promise_new`, `rt_promise_resolve`, `rt_promise_reject`, `rt_promise_adopt`, `rt_promise_followers`, `rt_await`, `rt_microtask_enqueue` (FR-011)
- [ ] T018 [US2] M2, once 018 exists: `crates/rt-abi/src/lib.rs`: ABI version constant and cache invalidation test with 018 (FR-014)
- [x] T019 [US2] `crates/rtc-codegen-cranelift/tests/calls.rs`: generated-code check that runtime calls are plain C calls on both targets (FR-010, SC-003)

## Phase 3: closing

- [ ] T020 layout tests on both targets in development and release builds; Miri and coverage of `rt-abi` at 95 % (SC-001)

## Phase 4: strings for the lowering of 009 (story 2)

- [x] T021 [US2] `crates/rt-abi/tests/entry_points/strings.rs` first, against the reference engine, then `crates/rt-abi/src/string_methods.rs` and `string_entry.rs`: `rt_string_length`, `rt_string_build`, `rt_string_built`, `rt_string_equals`, `rt_string_next`, `rt_string_symbol`, `rt_string_char_at`, `rt_string_char_code_at`, `rt_string_code_point_at`, `rt_string_from_code_point`, `rt_string_slice`, `rt_string_substring`, `rt_string_index_of`, `rt_string_last_index_of`, `rt_string_starts_with`, `rt_string_ends_with`, `rt_string_repeat`, `rt_string_pad`, `rt_string_trim`, `rt_string_replace`, `rt_string_split`, `rt_string_join`, `rt_string_to_lower_case`, `rt_string_to_upper_case`, `rt_string_is_well_formed`, `rt_string_to_well_formed`, `rt_string_buffer_new`, `rt_string_buffer_append`, `rt_string_buffer_finish`, `rt_integer_to_string`, `rt_unsigned_to_string` (FR-011)

## Phase 5: layouts of types that come later (story 1)

- [ ] T022 [US1] once 022 and the state machines of 009 exist: the rows of `decimal` and of a continuation in `crates/rtc-codegen-harness/tests/layouts/` (FR-009, FR-013)

## Phase 6: numbers for `Number` and `Math` of 019 (story 2)

- [x] T023 [US2] `crates/rt-abi/tests/entry_points/values.rs` first, then `crates/rt-abi/src/number_entry.rs` and `math_entry.rs`: `rt_number_parse_float`, `rt_number_parse_int`, `rt_number_to_exponential`, `rt_number_to_fixed`, `rt_number_to_precision`, `rt_math_acos`, `rt_math_acosh`, `rt_math_asin`, `rt_math_asinh`, `rt_math_atan`, `rt_math_atan2`, `rt_math_atanh`, `rt_math_cbrt`, `rt_math_clz32`, `rt_math_cos`, `rt_math_cosh`, `rt_math_exp`, `rt_math_expm1`, `rt_math_f16round`, `rt_math_hypot`, `rt_math_log`, `rt_math_log10`, `rt_math_log1p`, `rt_math_log2`, `rt_math_random`, `rt_math_sin`, `rt_math_sinh`, `rt_math_tan`, `rt_math_tanh` (FR-011)
- [x] T024 [US2] `crates/rt-abi/tests/entry_points/values.rs` first, then `crates/rt-abi/src/uri_entry.rs`: `rt_string_uri_encode`, `rt_string_uri_decode` (FR-011)
- [x] T025 [US2] `crates/rt-abi/tests/entry_points/exceptions.rs` first, then `crates/rt-abi/src/entry.rs` and `bigint_entry.rs`: `rt_bigint_compare_number`, `rt_bigint_from_number`, `rt_bigint_from_string`, `rt_bigint_to_number`, `rt_property_type_fail`, `rt_cast_fail`, `rt_value_is_array`, `rt_object_freeze`, `rt_object_is_frozen` (FR-011)
- [x] T026 [US2] `crates/rt-std-lang/tests/string.rs` and `crates/rt-abi/tests/entry_points/strings.rs` first, then `crates/rt-std-lang/src/string.rs`, `locale.rs` and `crates/rt-abi/src/unicode_entry.rs`: `rt_string_normalize`, `rt_string_to_locale_case`, `rt_locale_checked` (FR-011)

## Phase 7: the keys of `Map` and `Set` of 019 (story 2)

- [x] T027 [US2] `crates/rt-abi/tests/entry_points/hashes.rs` first, then `crates/rt-abi/src/hash_entry.rs`: `rt_string_hash`, `rt_number_hash`, `rt_bigint_hash`, `rt_object_hash` (FR-011)

## Phase 8: `Date` and `JSON` of 019 (story 2)

- [x] T028 [US2] `crates/rt-std-lang/tests/date.rs` and `crates/rt-abi/tests/entry_points/values.rs` first, then `crates/rt-std-lang/src/date.rs` and `crates/rt-abi/src/date_entry.rs`: `rt_date_now`, `rt_date_offset`, `rt_date_parse`, `rt_date_zone_name` (FR-011)
- [x] T029 [US2] `crates/rt-gc/tests/collect.rs` and `crates/rt-abi/tests/entry_points/json.rs` first, then `crates/rt-gc/src/type_info.rs`, `crates/rt-abi/src/dynamic.rs` and `json_entry.rs`: `rt_json_parse`, `rt_json_object`, `rt_json_element`, `rt_dynamic_keys`, `rt_dynamic_values`, `rt_dynamic_find`, `rt_list_length`, `rt_unknown_list` (FR-011)
- [x] T030 [US2] `crates/rt-abi/tests/entry_points/json.rs` first, then `crates/rt-abi/src/json_write.rs`: `rt_json_string`, `rt_json_number`, `rt_json_integer`, `rt_json_key`, `rt_json_enter`, `rt_json_leave`, `rt_json_bigint_fail`, `rt_json_indent` (FR-011)

## Phase 9: the text of 025 (story 2)

- [x] T031 [US2] `crates/rt-std-text/tests/` and `crates/rt-abi/tests/entry_points/strings.rs` first, then `crates/rt-std-text/src/` and `crates/rt-abi/src/text_entry.rs`: `rt_text_class`, `rt_text_fold`, `rt_text_is_word`, `rt_text_segments`, `rt_text_title`, `rt_text_unescape`, `rt_text_width` (FR-011)

## Phase 10: the bytes of `ArrayBuffer` of 019 (story 2)

- [x] T032 [US2] `crates/rt-std-encoding/tests/encoding/into.rs` and `crates/rt-abi/tests/entry_points/bytes.rs` first, then `crates/rt-std-encoding/src/into.rs`, `crates/rt-abi/src/bytes.rs` and `bytes_entry.rs`: `rt_bytes_resize`, `rt_bytes_take`, `rt_bytes_copy`, `rt_bytes_sort`, `rt_bytes_get_number`, `rt_bytes_set_number`, `rt_bytes_get_bigint`, `rt_bytes_set_bigint`, `rt_bytes_to_base64`, `rt_bytes_to_hex`, `rt_bytes_from_base64`, `rt_bytes_from_hex` (FR-005, FR-011)

## Phase 11: the regular expressions of `rt:text` (story 2)

- [x] T033 [US2] `crates/rt-abi/tests/entry_points/regexes.rs` first, then `crates/rt-abi/src/regex_entry.rs`: `rt_regex_known`, `rt_regex_matches`, `rt_regex_names`, `rt_regex_replace`, `rt_regex_split`, `rt_regex_test` (FR-011)

## Phase 12: symbols as values, of 019 (story 2)

- [x] T034 [US2] `crates/rt-abi/tests/entry_points/symbol_values.rs` first, then `crates/rt-gc/src/type_info.rs` and `crates/rt-abi/src/symbol.rs`: `rt_symbol_new`, `rt_symbol_known`, `rt_symbol_convert_fail` (FR-011)

## Phase 13: the weak references of 019 (story 2)

- [x] T035 [US2] `crates/rt-abi/tests/entry_points/weak.rs` first, then `crates/rt-abi/src/weak_entry.rs` and `crates/rt-runtime/src/memory.rs`: `rt_weak_new`, `rt_weak_value`, `rt_weak_deref` (FR-005, FR-011)

## Phase 14: the keys of 023 (story 2)

- [x] T036 [US2] `crates/rt-abi/tests/entry_points/hashes.rs` first, then `crates/rt-abi/src/hash_entry.rs`: `rt_integer_hash`, `rt_hash_join` (FR-011)

## Phase 15: the locales of 019 (story 2)

- [x] T037 [US2] `crates/rt-std-lang/tests/intl/service.rs` and `crates/rt-abi/tests/entry_points/intl.rs` first, then `crates/rt-std-lang/src/intl/service.rs` and `crates/rt-abi/src/intl_entry.rs`: `rt_intl_resolve`, `rt_intl_values`, `rt_intl_ask`, `rt_intl_number`, `rt_intl_date`, `rt_intl_compare` (FR-011)

## Phase 16: the decimals of 022 (story 2)

- [x] T038 [US2] `crates/rt-abi/tests/entry_points/decimals.rs` and `tests/decimal.rs` first, then `crates/rt-abi/src/decimal_math.rs`, `wide.rs`, `decimal_entry.rs` and `bigint_entry.rs`: `rt_decimal_add`, `rt_decimal_multiply`, `rt_decimal_divide`, `rt_decimal_remainder`, `rt_decimal_round`, `rt_decimal_with_scale`, `rt_decimal_negate`, `rt_decimal_compare`, `rt_decimal_scale`, `rt_decimal_parse`, `rt_decimal_from_long`, `rt_decimal_from_number`, `rt_decimal_to_long`, `rt_decimal_to_number`, `rt_decimal_to_string`, `rt_bigint_low` (FR-011, FR-013)

## Phase 18: the bytes of 024 (story 2)

- [x] T040 [US2] `crates/rt-abi/tests/entry_points/shared_bytes.rs` and `tests/byte_search.rs` first, then `crates/rt-abi/src/shared_bytes.rs` and `byte_search.rs`: `rt_bytes_check`, `rt_bytes_compare`, `rt_bytes_in_text`, `rt_bytes_index_of`, `rt_bytes_index_of_byte`, `rt_bytes_put_text`, `rt_bytes_same`, `rt_bytes_to_text` (FR-011)
- [x] T045 [US2] `crates/rt-std-validate/tests/` and `crates/rt-abi/tests/entry_points/strings.rs` first, then `crates/rt-std-validate/src/` and `crates/rt-abi/src/text_entry.rs`: `rt_text_graphemes`, `rt_text_has_format` (FR-011)
