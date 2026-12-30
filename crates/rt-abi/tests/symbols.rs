//! The exported symbols are those of the contract (010 SC-002): the entry points of `contracts/api-rt-abi.md`
//! and the contracts beside it, with those of the process (039) and of the tests (055), all of them and no other. The engine defines `rt_need_preempt` (D-057).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rt_abi::entry::{EntryPoint, entry_points};

const ENGINE: &str = "rt_need_preempt";

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("a file of the repository")
}

/// The headings of the contract that name a function.
fn contract() -> BTreeSet<String> {
    let files = [
        "api-rt-abi.md",
        "api-rt-abi-bytes.md",
        "api-rt-abi-calls.md",
        "api-rt-abi-hashes.md",
        "api-rt-abi-cores.md",
        "api-rt-abi-crypto.md",
        "api-rt-abi-decimal.md",
        "api-rt-abi-globals.md",
        "api-rt-abi-logs.md",
        "api-rt-abi-numbers.md",
        "api-rt-abi-strings.md",
        "api-rt-abi-symbols.md",
        "api-rt-abi-text.md",
        "api-rt-abi-time.md",
        "api-rt-abi-turns.md",
        "api-rt-abi-web.md",
        "api-weak-cells.md",
        "../../026-rt-json/contracts/api-rt-abi-json.md",
    ];
    let mut text = files.map(|file| read(&format!("../../specs/010-abi-and-values/contracts/{file}"))).concat();
    let others = [
        "060-ffi/contracts/ffi-calls.md",
        "039-rt-cli-config/contracts/api-process.md",
        "055-rt-test-and-bench/contracts/api-test-process.md",
    ];
    text.extend(others.map(|file| read(&format!("../../specs/{file}"))));
    text.lines().filter_map(|line| line.strip_prefix("### `")?.strip_suffix('`').map(str::to_owned)).collect()
}

#[test]
fn the_entry_points_are_those_of_the_contract() {
    let mut defined: BTreeSet<String> = entry_points().iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(defined.len(), entry_points().len(), "no name twice");
    assert!(defined.insert(ENGINE.to_owned()), "the engine defines it, not this crate");
    assert_eq!(defined, contract());
}

/// The name in a function signature.
fn function_name(line: &str) -> Option<&str> {
    line.split("fn ").nth(1)?.split('(').next()
}

/// The files of `folder` and of the folders in it.
fn sources(folder: &Path) -> Vec<PathBuf> {
    let paths = std::fs::read_dir(folder).expect("the sources").map(|entry| entry.expect("a source").path());
    paths.flat_map(|path| if path.is_dir() { sources(&path) } else { vec![path] }).collect()
}

#[test]
fn no_other_function_is_exported() {
    let mut exported = BTreeSet::new();
    for path in sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
        let text = std::fs::read_to_string(path).expect("a source");
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let follows = |marker: &str| line.trim() == marker;
            if follows("#[unsafe(no_mangle)]") || follows("throwing! {") {
                let name = lines[at + 1..].iter().find_map(|line| function_name(line)).expect("a function");
                exported.insert(name.to_owned());
            }
        }
    }
    // The macro that writes the functions of `throwing!`.
    assert!(exported.remove("$name"));
    let defined: BTreeSet<String> = entry_points().iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(exported, defined);
}

macro_rules! linked {
    ($($name:ident),*) => {{
        unsafe extern "C" {
            $(fn $name();)*
        }
        [$((stringify!($name), $name as *const ())),*]
    }};
}

/// The string methods, as compiled code names them.
fn linked_string_methods() -> [EntryPoint; 45] {
    linked!(
        rt_string_length,
        rt_string_equals,
        rt_string_next,
        rt_string_symbol,
        rt_string_char_at,
        rt_string_char_code_at,
        rt_string_code_point_at,
        rt_string_from_code_point,
        rt_string_slice,
        rt_string_substring,
        rt_string_index_of,
        rt_string_last_index_of,
        rt_string_starts_with,
        rt_string_ends_with,
        rt_string_repeat,
        rt_string_pad,
        rt_string_trim,
        rt_string_replace,
        rt_string_split,
        rt_string_join,
        rt_string_to_lower_case,
        rt_string_to_upper_case,
        rt_string_is_well_formed,
        rt_string_to_well_formed,
        rt_string_uri_decode,
        rt_string_uri_encode,
        rt_string_normalize,
        rt_string_to_locale_case,
        rt_locale_checked,
        rt_text_class,
        rt_text_fold,
        rt_text_graphemes,
        rt_text_has_format,
        rt_text_is_word,
        rt_text_segments,
        rt_text_title,
        rt_text_unescape,
        rt_text_width,
        rt_string_buffer_new,
        rt_string_buffer_append,
        rt_string_buffer_finish,
        rt_string_build,
        rt_string_built,
        rt_integer_to_string,
        rt_unsigned_to_string
    )
}

/// Those over the bytes of an `ArrayBuffer`.
fn linked_bytes() -> [EntryPoint; 12] {
    linked!(
        rt_bytes_resize,
        rt_bytes_take,
        rt_bytes_copy,
        rt_bytes_sort,
        rt_bytes_get_number,
        rt_bytes_set_number,
        rt_bytes_get_bigint,
        rt_bytes_set_bigint,
        rt_bytes_to_base64,
        rt_bytes_to_hex,
        rt_bytes_from_base64,
        rt_bytes_from_hex
    )
}

/// Those of errors and of what ends a program.
fn linked_failures() -> [EntryPoint; 18] {
    linked!(
        rt_throw,
        rt_catch,
        rt_personality,
        rt_error_capture,
        rt_error_suppress,
        rt_error_stack,
        rt_error_stack_limit,
        rt_error_set_stack_limit,
        rt_checked_cast_fail,
        rt_null_assertion_fail,
        rt_overflow_fail,
        rt_div_zero_fail,
        rt_index_gap_fail,
        rt_property_type_fail,
        rt_cast_fail,
        rt_group_fail,
        rt_tdz_fail,
        rt_arena_violation
    )
}

/// The other functions.
fn linked_functions() -> [EntryPoint; 40] {
    linked!(
        rt_alloc_heap,
        rt_alloc_arena,
        rt_alloc_beside,
        rt_alloc_array,
        rt_array_grow,
        rt_array_kept,
        rt_write_barrier,
        rt_string_from_utf8,
        rt_string_concat,
        rt_string_compare,
        rt_string_utf16_index,
        rt_number_to_string,
        rt_string_to_number,
        rt_bigint_binary,
        rt_bigint_unary,
        rt_bigint_compare,
        rt_bigint_compare_number,
        rt_bigint_compare_string,
        rt_bigint_from_number,
        rt_bigint_from_string,
        rt_bigint_low,
        rt_bigint_to_number,
        rt_value_is_array,
        rt_object_freeze,
        rt_array_lock,
        rt_array_write_check,
        rt_object_is_frozen,
        rt_bigint_to_string,
        rt_preempt_yield,
        rt_promise_new,
        rt_promise_resolve,
        rt_promise_reject,
        rt_promise_adopt,
        rt_promise_followers,
        rt_await,
        rt_microtask_enqueue,
        rt_stack_check,
        rt_number_remainder,
        rt_number_power,
        rt_number_to_int32
    )
}

fn linked_cores() -> [EntryPoint; 8] {
    linked!(
        rt_core_asked,
        rt_core_count,
        rt_core_id,
        rt_core_kind,
        rt_core_next,
        rt_core_send,
        rt_core_take,
        rt_core_wait
    )
}

fn linked_logs() -> [EntryPoint; 6] {
    linked!(rt_log_change, rt_log_dropped, rt_log_fatal, rt_log_open, rt_log_write, rt_program_setting)
}

fn linked_contexts() -> [EntryPoint; 4] {
    linked!(rt_task_context, rt_task_context_set, rt_value_key, rt_value_size)
}

fn linked_dates() -> [EntryPoint; 11] {
    linked!(
        rt_clone_list,
        rt_console_time,
        rt_console_write,
        rt_date_now,
        rt_date_offset,
        rt_date_parse,
        rt_date_zone_name,
        rt_timer_clear,
        rt_timer_is_live,
        rt_timer_new,
        rt_timer_wait
    )
}

fn linked_ffi() -> [EntryPoint; 6] {
    linked!(rt_ffi_bytes, rt_ffi_finish, rt_ffi_start, rt_ffi_text, rt_ffi_throw, rt_ffi_wait)
}

fn linked_intl() -> [EntryPoint; 6] {
    linked!(rt_intl_ask, rt_intl_compare, rt_intl_date, rt_intl_number, rt_intl_resolve, rt_intl_values)
}

fn linked_times() -> [EntryPoint; 12] {
    linked!(
        rt_time_duration,
        rt_time_monotonic,
        rt_time_name,
        rt_time_now,
        rt_zone_count,
        rt_zone_cron,
        rt_zone_find,
        rt_zone_instant,
        rt_zone_name,
        rt_zone_next,
        rt_zone_offset,
        rt_zone_system
    )
}

fn linked_json() -> [EntryPoint; 34] {
    linked!(
        rt_dynamic_find,
        rt_dynamic_keys,
        rt_dynamic_values,
        rt_json_bigint_fail,
        rt_json_element,
        rt_json_enter,
        rt_json_indent,
        rt_json_integer,
        rt_json_key,
        rt_json_leave,
        rt_json_number,
        rt_json_object,
        rt_json_parse,
        rt_json_read_back,
        rt_json_read_decimal,
        rt_json_read_end,
        rt_json_read_enter,
        rt_json_read_integer,
        rt_json_read_is_decimal,
        rt_json_read_key,
        rt_json_read_more,
        rt_json_read_next,
        rt_json_read_open,
        rt_json_read_paths,
        rt_json_read_place,
        rt_json_read_raw,
        rt_json_read_scalar,
        rt_json_read_skip,
        rt_json_read_text,
        rt_json_read_unique,
        rt_json_read_unknown,
        rt_json_string,
        rt_list_length,
        rt_unknown_list
    )
}

fn linked_math() -> [(&'static str, *const ()); 29] {
    linked!(
        rt_math_acos,
        rt_math_acosh,
        rt_math_asin,
        rt_math_asinh,
        rt_math_atan,
        rt_math_atan2,
        rt_math_atanh,
        rt_math_cbrt,
        rt_math_clz32,
        rt_math_cos,
        rt_math_cosh,
        rt_math_exp,
        rt_math_expm1,
        rt_math_f16round,
        rt_math_hypot,
        rt_math_log,
        rt_math_log10,
        rt_math_log1p,
        rt_math_log2,
        rt_math_random,
        rt_math_sin,
        rt_math_sinh,
        rt_math_tan,
        rt_math_tanh,
        rt_number_parse_float,
        rt_number_parse_int,
        rt_number_to_exponential,
        rt_number_to_fixed,
        rt_number_to_precision
    )
}

fn linked_regexes() -> [EntryPoint; 11] {
    linked!(
        rt_match_list,
        rt_group_place,
        rt_match_record,
        rt_regex_escape,
        rt_regex_known,
        rt_regex_matches,
        rt_regex_names,
        rt_regex_replace,
        rt_regex_source,
        rt_regex_split,
        rt_regex_test
    )
}

fn linked_hashes() -> [EntryPoint; 9] {
    linked!(
        rt_comptime_read,
        rt_bigint_hash,
        rt_hash_join,
        rt_hash_secret,
        rt_constant_copy,
        rt_integer_hash,
        rt_number_hash,
        rt_object_hash,
        rt_string_hash
    )
}

fn linked_symbols() -> [EntryPoint; 3] {
    linked!(rt_symbol_convert_fail, rt_symbol_known, rt_symbol_new)
}

fn linked_shared_bytes() -> [EntryPoint; 8] {
    linked!(
        rt_bytes_check,
        rt_bytes_compare,
        rt_bytes_in_text,
        rt_bytes_index_of,
        rt_bytes_index_of_byte,
        rt_bytes_put_text,
        rt_bytes_same,
        rt_bytes_to_text
    )
}

fn linked_crypto() -> [EntryPoint; 5] {
    linked!(rt_crypto_hasher_digest, rt_crypto_hasher_new, rt_crypto_hasher_update, rt_crypto_run, rt_crypto_start)
}

fn linked_byte_texts() -> [EntryPoint; 2] {
    linked!(rt_bytes_from_encoded, rt_bytes_to_encoded)
}

fn linked_requests() -> [EntryPoint; 6] {
    linked!(
        rt_request_answer,
        rt_request_fail,
        rt_request_has_body,
        rt_request_headers,
        rt_request_part,
        rt_request_taken
    )
}

fn linked_calls() -> [EntryPoint; 13] {
    linked!(
        rt_call_bytes,
        rt_call_cancel,
        rt_call_end,
        rt_call_failed,
        rt_call_new,
        rt_call_now,
        rt_call_number,
        rt_call_put_bytes,
        rt_call_put_number,
        rt_call_put_text,
        rt_call_start,
        rt_call_text,
        rt_call_texts
    )
}

fn linked_lifecycle() -> [EntryPoint; 1] {
    linked!(rt_lifecycle_module)
}

fn linked_process() -> [EntryPoint; 13] {
    linked!(
        rt_process_arguments,
        rt_process_exit,
        rt_process_folder,
        rt_process_variables,
        rt_reload_count,
        rt_reload_wait,
        rt_settings_read,
        rt_settings_tell,
        rt_terminal_columns,
        rt_terminal_is,
        rt_terminal_line,
        rt_terminal_wait,
        rt_terminal_write
    )
}

fn linked_tests() -> [EntryPoint; 10] {
    linked!(
        rt_test_clock_pending,
        rt_test_clock_start,
        rt_test_clock_step,
        rt_test_clock_stop,
        rt_test_cover,
        rt_test_covered,
        rt_test_seed,
        rt_test_time,
        rt_test_timers,
        rt_test_wait
    )
}

fn linked_encodings() -> [EntryPoint; 8] {
    linked!(
        rt_base64_read,
        rt_base64_write,
        rt_encoding_decode,
        rt_encoding_name,
        rt_encoding_number,
        rt_encoding_put,
        rt_encoding_size,
        rt_encoding_units
    )
}

fn linked_compression() -> [EntryPoint; 5] {
    linked!(rt_compression_close, rt_compression_feed, rt_compression_finish, rt_compression_open, rt_compression_take)
}

fn linked_urls() -> [EntryPoint; 9] {
    linked!(
        rt_form_pairs,
        rt_form_parts,
        rt_form_text,
        rt_url_origin,
        rt_url_parse,
        rt_url_pattern,
        rt_url_pattern_input,
        rt_url_places,
        rt_url_set
    )
}

fn linked_decimals() -> [EntryPoint; 15] {
    linked!(
        rt_decimal_add,
        rt_decimal_compare,
        rt_decimal_divide,
        rt_decimal_from_long,
        rt_decimal_from_number,
        rt_decimal_multiply,
        rt_decimal_negate,
        rt_decimal_parse,
        rt_decimal_remainder,
        rt_decimal_round,
        rt_decimal_scale,
        rt_decimal_to_long,
        rt_decimal_to_number,
        rt_decimal_to_string,
        rt_decimal_with_scale
    )
}

fn linked_cells() -> [EntryPoint; 3] {
    linked!(rt_weak_deref, rt_weak_new, rt_weak_value)
}

#[test]
fn compiled_code_links_with_each_name() {
    let values = [
        &linked_string_methods()[..],
        &linked_cores(),
        &linked_contexts(),
        &linked_dates(),
        &linked_logs(),
        &linked_ffi(),
        &linked_times(),
        &linked_intl(),
        &linked_json(),
        &linked_math(),
        &linked_bytes(),
        &linked_shared_bytes(),
        &linked_crypto(),
    ]
    .concat();
    let groups = [
        &linked_functions()[..],
        &linked_failures(),
        &linked_hashes(),
        &linked_symbols(),
        &linked_regexes(),
        &linked_cells(),
        &linked_decimals(),
        &linked_urls(),
        &linked_encodings(),
        &linked_compression(),
        &linked_requests(),
        &linked_byte_texts(),
        &linked_calls(),
        &linked_lifecycle(),
        &linked_process(),
        &linked_tests(),
    ];
    let mut linked = [&groups.concat()[..], &values].concat();
    let mut defined = entry_points();
    linked.sort_unstable();
    defined.sort_unstable();
    assert_eq!(defined, linked);
}
