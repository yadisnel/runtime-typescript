//! The runtime functions the lowering calls, with the signatures of 010 (`contracts/api-rt-abi.md`).

use rtc_ir::{Module, Op, RuntimeFunction, Signature, Type};

/// What a runtime function takes and gives.
struct Entry {
    name: &'static str,
    params: &'static [Type],
    ret: Type,
    safepoint: bool,
    nothrow: bool,
}

/// A function of numbers that throws nothing.
const fn of_numbers(name: &'static str, params: &'static [Type], ret: Type) -> Entry {
    Entry { name, params, ret, safepoint: false, nothrow: true }
}

/// A function that gives a text for a locale.
const fn of_locale(name: &'static str, params: &'static [Type]) -> Entry {
    Entry { name, params, ret: Type::Str, safepoint: true, nothrow: false }
}

/// A function over the bytes of an `ArrayBuffer` that throws nothing.
const fn of_bytes(name: &'static str, params: &'static [Type], ret: Type) -> Entry {
    Entry { name, params, ret, safepoint: false, nothrow: true }
}

/// A function of the process, of its terminal or of its tests that throws nothing and makes no object.
const fn of_process(name: &'static str, params: &'static [Type], ret: Type) -> Entry {
    Entry { name, params, ret, safepoint: false, nothrow: true }
}

/// A function that may throw an error, which it makes in the heap.
const fn throwing(name: &'static str, params: &'static [Type], ret: Type) -> Entry {
    Entry { name, params, ret, safepoint: true, nothrow: false }
}

/// A function that gives the text of a number.
const fn text_of_number(name: &'static str) -> Entry {
    Entry { name, params: &[Type::F64, Type::I32, Type::I8], ret: Type::Str, safepoint: true, nothrow: false }
}

const ENTRIES: &[Entry] = &[
    Entry {
        name: "rt_string_concat",
        params: &[Type::Str, Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_integer_to_string",
        params: &[Type::I64, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    throwing("rt_array_kept", &[Type::Ptr], Type::Ptr),
    text_of_number("rt_number_to_exponential"),
    text_of_number("rt_number_to_fixed"),
    text_of_number("rt_number_to_precision"),
    text_of_number("rt_number_to_string"),
    of_numbers("rt_date_now", &[], Type::I64),
    of_numbers("rt_date_offset", &[Type::I64, Type::I8], Type::I64),
    of_numbers("rt_date_parse", &[Type::Str], Type::F64),
    Entry {
        name: "rt_date_zone_name",
        params: &[Type::I64, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    of_locale("rt_intl_ask", &[Type::I32, Type::Str, Type::Str, Type::I8]),
    of_numbers("rt_intl_compare", &[Type::Str, Type::Str, Type::Str], Type::I32),
    of_locale("rt_intl_date", &[Type::I32, Type::Str, Type::I64, Type::I8]),
    of_locale("rt_intl_number", &[Type::Str, Type::F64, Type::I8]),
    of_locale("rt_intl_resolve", &[Type::I32, Type::Str, Type::Str, Type::I8]),
    of_locale("rt_intl_values", &[Type::I32, Type::Str, Type::Str, Type::I8]),
    of_numbers("rt_time_duration", &[Type::Str], Type::I64),
    of_numbers("rt_time_monotonic", &[], Type::I64),
    Entry {
        name: "rt_time_name",
        params: &[Type::Str, Type::I32, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    of_numbers("rt_time_now", &[], Type::I64),
    of_numbers("rt_zone_count", &[], Type::I32),
    of_numbers("rt_zone_cron", &[Type::I32, Type::Str, Type::I64], Type::I64),
    of_numbers("rt_zone_find", &[Type::Str], Type::I32),
    of_numbers("rt_zone_instant", &[Type::I32, Type::I64], Type::I64),
    Entry { name: "rt_zone_name", params: &[Type::I32, Type::I8], ret: Type::Str, safepoint: true, nothrow: false },
    of_numbers("rt_zone_next", &[Type::I32, Type::I64], Type::I64),
    of_numbers("rt_zone_offset", &[Type::I32, Type::I64], Type::I32),
    of_numbers("rt_zone_system", &[], Type::I32),
    of_numbers("rt_math_acos", &[Type::F64], Type::F64),
    of_numbers("rt_math_acosh", &[Type::F64], Type::F64),
    of_numbers("rt_math_asin", &[Type::F64], Type::F64),
    of_numbers("rt_math_asinh", &[Type::F64], Type::F64),
    of_numbers("rt_math_atan", &[Type::F64], Type::F64),
    of_numbers("rt_math_atan2", &[Type::F64, Type::F64], Type::F64),
    of_numbers("rt_math_atanh", &[Type::F64], Type::F64),
    of_numbers("rt_math_cbrt", &[Type::F64], Type::F64),
    of_numbers("rt_math_clz32", &[Type::F64], Type::I32),
    of_numbers("rt_math_cos", &[Type::F64], Type::F64),
    of_numbers("rt_math_cosh", &[Type::F64], Type::F64),
    of_numbers("rt_math_exp", &[Type::F64], Type::F64),
    of_numbers("rt_math_expm1", &[Type::F64], Type::F64),
    of_numbers("rt_math_f16round", &[Type::F64], Type::F64),
    of_numbers("rt_math_hypot", &[Type::F64, Type::F64], Type::F64),
    of_numbers("rt_math_log", &[Type::F64], Type::F64),
    of_numbers("rt_math_log10", &[Type::F64], Type::F64),
    of_numbers("rt_math_log1p", &[Type::F64], Type::F64),
    of_numbers("rt_math_log2", &[Type::F64], Type::F64),
    of_numbers("rt_math_random", &[], Type::F64),
    of_numbers("rt_math_sin", &[Type::F64], Type::F64),
    of_numbers("rt_math_sinh", &[Type::F64], Type::F64),
    of_numbers("rt_math_tan", &[Type::F64], Type::F64),
    of_numbers("rt_math_tanh", &[Type::F64], Type::F64),
    of_numbers("rt_number_parse_float", &[Type::Str], Type::F64),
    of_numbers("rt_number_parse_int", &[Type::Str, Type::I32], Type::F64),
    Entry { name: "rt_string_to_number", params: &[Type::Str], ret: Type::F64, safepoint: false, nothrow: true },
    Entry {
        name: "rt_string_char_at",
        params: &[Type::Str, Type::I64, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_char_code_at",
        params: &[Type::Str, Type::I64],
        ret: Type::F64,
        safepoint: true,
        nothrow: true,
    },
    Entry {
        name: "rt_string_code_point_at",
        params: &[Type::Str, Type::I64],
        ret: Type::I32,
        safepoint: true,
        nothrow: true,
    },
    Entry {
        name: "rt_string_ends_with",
        params: &[Type::Str, Type::Str, Type::I64],
        ret: Type::I8,
        safepoint: true,
        nothrow: true,
    },
    Entry {
        name: "rt_string_from_code_point",
        params: &[Type::I32, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_index_of",
        params: &[Type::Str, Type::Str, Type::I64],
        ret: Type::I64,
        safepoint: true,
        nothrow: true,
    },
    Entry { name: "rt_string_is_well_formed", params: &[Type::Str], ret: Type::I8, safepoint: false, nothrow: true },
    Entry {
        name: "rt_string_last_index_of",
        params: &[Type::Str, Type::Str, Type::I64],
        ret: Type::I64,
        safepoint: true,
        nothrow: true,
    },
    Entry { name: "rt_string_length", params: &[Type::Str], ret: Type::I64, safepoint: false, nothrow: true },
    Entry {
        name: "rt_string_pad",
        params: &[Type::Str, Type::I64, Type::Str, Type::I8, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_repeat",
        params: &[Type::Str, Type::I64, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_replace",
        params: &[Type::Str, Type::Str, Type::Str, Type::I8, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_slice",
        params: &[Type::Str, Type::I64, Type::I64, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_split",
        params: &[Type::Str, Type::Str, Type::I64, Type::I8],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_starts_with",
        params: &[Type::Str, Type::Str, Type::I64],
        ret: Type::I8,
        safepoint: true,
        nothrow: true,
    },
    Entry {
        name: "rt_string_substring",
        params: &[Type::Str, Type::I64, Type::I64, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_to_lower_case",
        params: &[Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_to_upper_case",
        params: &[Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_uri_decode",
        params: &[Type::Str, Type::I8, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_uri_encode",
        params: &[Type::Str, Type::I8, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_locale_checked", params: &[Type::Str], ret: Type::Str, safepoint: true, nothrow: false },
    Entry {
        name: "rt_string_normalize",
        params: &[Type::Str, Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_text_segments",
        params: &[Type::Str, Type::I32, Type::I8],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_comptime_read",
        params: &[Type::Str, Type::I32, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_text_unescape", params: &[Type::Str, Type::I8], ret: Type::Str, safepoint: true, nothrow: false },
    Entry { name: "rt_text_fold", params: &[Type::Str, Type::I8], ret: Type::Str, safepoint: true, nothrow: false },
    Entry {
        name: "rt_text_title",
        params: &[Type::Str, Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_regex_known",
        params: &[Type::Str, Type::Str, Type::Ptr],
        ret: Type::Void,
        safepoint: false,
        nothrow: true,
    },
    Entry {
        name: "rt_regex_names",
        params: &[Type::Str, Type::Str, Type::I8],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_regex_test",
        params: &[Type::Str, Type::Str, Type::Str],
        ret: Type::I64,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_regex_matches",
        params: &[Type::Str, Type::Str, Type::Str, Type::I64, Type::I64, Type::I8],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_regex_split",
        params: &[Type::Str, Type::Str, Type::Str, Type::I64, Type::I8],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_regex_replace",
        params: &[Type::Str, Type::Str, Type::Str, Type::Str, Type::I64, Type::I8, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_match_list",
        params: &[Type::Ptr, Type::Ptr, Type::I8],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_group_place", params: &[Type::Ptr, Type::I64], ret: Type::I64, safepoint: false, nothrow: true },
    Entry { name: "rt_match_record", params: &[Type::Ptr], ret: Type::Ptr, safepoint: false, nothrow: true },
    Entry { name: "rt_regex_escape", params: &[Type::Str, Type::I8], ret: Type::Str, safepoint: true, nothrow: false },
    Entry { name: "rt_regex_source", params: &[Type::Str, Type::I8], ret: Type::Str, safepoint: true, nothrow: false },
    throwing("rt_url_parse", &[Type::Str, Type::Str, Type::I8, Type::I8], Type::Str),
    throwing("rt_url_places", &[Type::Str, Type::I8], Type::Ptr),
    throwing("rt_url_set", &[Type::Str, Type::I64, Type::Str, Type::I8], Type::Str),
    throwing("rt_url_origin", &[Type::Str, Type::I8], Type::Str),
    throwing("rt_process_arguments", &[Type::I8], Type::Ptr),
    of_process("rt_process_exit", &[Type::I32], Type::Void),
    throwing("rt_process_folder", &[Type::I8], Type::Str),
    throwing("rt_process_variables", &[Type::I8], Type::Ptr),
    of_process("rt_reload_count", &[], Type::I64),
    of_process("rt_reload_wait", &[Type::Ptr, Type::I64], Type::Void),
    throwing("rt_settings_read", &[Type::Str, Type::I64, Type::I8], Type::Str),
    of_process("rt_settings_tell", &[Type::Str, Type::I64, Type::I32], Type::Void),
    of_process("rt_terminal_columns", &[Type::I64], Type::I64),
    of_process("rt_terminal_is", &[Type::I64], Type::I8),
    throwing("rt_terminal_line", &[Type::I8], Type::Str),
    of_process("rt_terminal_wait", &[Type::Ptr, Type::I8], Type::Void),
    of_process("rt_terminal_write", &[Type::I64, Type::Str], Type::Void),
    of_process("rt_test_clock_pending", &[], Type::I64),
    of_process("rt_test_clock_start", &[Type::I64], Type::Void),
    of_process("rt_test_clock_step", &[Type::I64], Type::I8),
    of_process("rt_test_clock_stop", &[], Type::Void),
    of_process("rt_test_cover", &[Type::I32], Type::Void),
    throwing("rt_test_covered", &[Type::I8], Type::Str),
    of_process("rt_test_seed", &[Type::I64], Type::Void),
    of_process("rt_test_time", &[], Type::I64),
    throwing("rt_test_timers", &[Type::I8], Type::Ptr),
    of_process("rt_test_wait", &[Type::Ptr, Type::I64], Type::Void),
    Entry { name: "rt_request_taken", params: &[], ret: Type::I64, safepoint: false, nothrow: true },
    Entry { name: "rt_request_has_body", params: &[Type::I64], ret: Type::I8, safepoint: false, nothrow: true },
    throwing("rt_request_part", &[Type::I64, Type::I64, Type::I8], Type::Str),
    throwing("rt_request_headers", &[Type::I64, Type::I8], Type::Ptr),
    Entry {
        name: "rt_request_fail",
        params: &[Type::I64, Type::I64, Type::Str, Type::Ptr, Type::Str],
        ret: Type::Void,
        safepoint: false,
        nothrow: true,
    },
    Entry {
        name: "rt_request_answer",
        params: &[Type::I64, Type::I64, Type::Str, Type::Ptr, Type::Str],
        ret: Type::Void,
        safepoint: false,
        nothrow: true,
    },
    of_numbers("rt_fs_module", &[], Type::I64),
    of_numbers("rt_sql_module", &[], Type::I64),
    of_numbers("rt_storage_module", &[], Type::I64),
    of_numbers("rt_http_client_module", &[], Type::I64),
    of_numbers("rt_lifecycle_module", &[], Type::I64),
    of_numbers("rt_request_module", &[], Type::I64),
    of_numbers("rt_mail_module", &[], Type::I64),
    of_numbers("rt_nats_module", &[], Type::I64),
    of_numbers("rt_social_module", &[], Type::I64),
    of_numbers("rt_telemetry_module", &[], Type::I64),
    of_numbers("rt_net_module", &[], Type::I64),
    of_numbers("rt_redis_module", &[], Type::I64),
    of_numbers("rt_call_new", &[Type::I64, Type::I64], Type::I64),
    of_numbers("rt_call_put_number", &[Type::I64, Type::I64], Type::Void),
    of_numbers("rt_call_put_text", &[Type::I64, Type::Str], Type::Void),
    of_numbers("rt_call_put_bytes", &[Type::I64, Type::Ptr, Type::I64, Type::I64], Type::Void),
    of_numbers("rt_call_start", &[Type::Ptr, Type::I64], Type::Void),
    of_numbers("rt_call_now", &[Type::I64], Type::Void),
    of_numbers("rt_call_cancel", &[Type::I64], Type::Void),
    of_numbers("rt_call_failed", &[Type::I64], Type::I8),
    of_numbers("rt_call_number", &[Type::I64, Type::I64], Type::I64),
    of_numbers("rt_call_end", &[Type::I64], Type::Void),
    throwing("rt_call_text", &[Type::I64, Type::I64, Type::I8], Type::Str),
    throwing("rt_call_texts", &[Type::I64, Type::I8], Type::Ptr),
    throwing("rt_call_bytes", &[Type::I64, Type::I64, Type::I8], Type::Ptr),
    throwing("rt_form_pairs", &[Type::Str, Type::I8], Type::Ptr),
    throwing("rt_form_text", &[Type::Ptr, Type::I8], Type::Str),
    throwing("rt_url_pattern", &[Type::Ptr, Type::I8], Type::Ptr),
    throwing("rt_url_pattern_input", &[Type::Ptr, Type::I8], Type::Ptr),
    throwing("rt_form_parts", &[Type::Ptr, Type::I64, Type::I64, Type::Str, Type::I8], Type::Ptr),
    throwing("rt_base64_read", &[Type::Str, Type::I8], Type::Str),
    throwing("rt_base64_write", &[Type::Str, Type::I8], Type::Str),
    throwing("rt_encoding_name", &[Type::I64, Type::I8], Type::Str),
    throwing(
        "rt_encoding_decode",
        &[Type::I64, Type::Ptr, Type::Ptr, Type::I64, Type::I64, Type::I64, Type::I8],
        Type::Str,
    ),
    of_bytes("rt_encoding_number", &[Type::Str], Type::I64),
    of_bytes("rt_encoding_size", &[Type::Str], Type::I64),
    of_bytes("rt_encoding_units", &[Type::Str, Type::I64], Type::I64),
    of_bytes("rt_encoding_put", &[Type::Ptr, Type::I64, Type::I64, Type::Str], Type::I64),
    of_bytes("rt_compression_open", &[Type::I64, Type::I8], Type::I64),
    of_bytes("rt_compression_feed", &[Type::I64, Type::Ptr, Type::I64, Type::I64], Type::I64),
    of_bytes("rt_compression_finish", &[Type::I64], Type::I64),
    of_bytes("rt_compression_take", &[Type::I64, Type::Ptr], Type::Void),
    of_bytes("rt_compression_close", &[Type::I64], Type::Void),
    Entry { name: "rt_text_is_word", params: &[Type::Str], ret: Type::I32, safepoint: false, nothrow: true },
    Entry { name: "rt_text_width", params: &[Type::Str], ret: Type::I64, safepoint: false, nothrow: true },
    Entry { name: "rt_text_graphemes", params: &[Type::Str], ret: Type::I64, safepoint: false, nothrow: true },
    Entry {
        name: "rt_text_has_format",
        params: &[Type::Str, Type::Str],
        ret: Type::I8,
        safepoint: false,
        nothrow: true,
    },
    Entry { name: "rt_text_class", params: &[Type::I64], ret: Type::I64, safepoint: false, nothrow: true },
    Entry {
        name: "rt_string_to_locale_case",
        params: &[Type::Str, Type::Str, Type::I8, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_to_well_formed",
        params: &[Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_trim",
        params: &[Type::Str, Type::I32, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_string_next", params: &[Type::Str, Type::I64], ret: Type::I64, safepoint: false, nothrow: true },
    Entry {
        name: "rt_string_symbol",
        params: &[Type::Str, Type::I64, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_join",
        params: &[Type::Ptr, Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_bigint_binary",
        params: &[Type::I32, Type::BigInt, Type::BigInt, Type::I8],
        ret: Type::BigInt,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_bigint_unary",
        params: &[Type::I32, Type::I64, Type::BigInt, Type::I8],
        ret: Type::BigInt,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_bigint_from_number",
        params: &[Type::F64, Type::I8],
        ret: Type::BigInt,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_bigint_from_string",
        params: &[Type::Str, Type::I8],
        ret: Type::BigInt,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_bigint_compare_number",
        params: &[Type::BigInt, Type::F64],
        ret: Type::F64,
        safepoint: false,
        nothrow: true,
    },
    Entry {
        name: "rt_bigint_compare_string",
        params: &[Type::BigInt, Type::Str],
        ret: Type::F64,
        safepoint: false,
        nothrow: true,
    },
    Entry { name: "rt_bigint_low", params: &[Type::BigInt], ret: Type::I64, safepoint: false, nothrow: true },
    Entry { name: "rt_bigint_to_number", params: &[Type::BigInt], ret: Type::F64, safepoint: false, nothrow: true },
    Entry {
        name: "rt_bigint_compare",
        params: &[Type::BigInt, Type::BigInt],
        ret: Type::I32,
        safepoint: false,
        nothrow: true,
    },
    Entry {
        name: "rt_bigint_to_string",
        params: &[Type::BigInt, Type::I32, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    throwing("rt_decimal_add", &[Type::Decimal, Type::Decimal], Type::Decimal),
    of_numbers("rt_decimal_compare", &[Type::Decimal, Type::Decimal], Type::I32),
    throwing("rt_decimal_divide", &[Type::Decimal, Type::Decimal, Type::I32, Type::I32], Type::Decimal),
    of_numbers("rt_decimal_from_long", &[Type::I64], Type::Decimal),
    throwing("rt_decimal_from_number", &[Type::F64, Type::I32, Type::I32], Type::Decimal),
    throwing("rt_decimal_multiply", &[Type::Decimal, Type::Decimal], Type::Decimal),
    of_numbers("rt_decimal_negate", &[Type::Decimal], Type::Decimal),
    throwing("rt_decimal_parse", &[Type::Str], Type::Decimal),
    throwing("rt_decimal_remainder", &[Type::Decimal, Type::Decimal], Type::Decimal),
    throwing("rt_decimal_round", &[Type::Decimal, Type::I32, Type::I32], Type::Decimal),
    of_numbers("rt_decimal_scale", &[Type::Decimal], Type::I32),
    throwing("rt_decimal_to_long", &[Type::Decimal, Type::I32], Type::I64),
    of_numbers("rt_decimal_to_number", &[Type::Decimal], Type::F64),
    throwing("rt_decimal_to_string", &[Type::Decimal, Type::I8], Type::Str),
    throwing("rt_decimal_with_scale", &[Type::Decimal, Type::I32], Type::Decimal),
    Entry {
        name: "rt_weak_new",
        params: &[Type::Ptr, Type::Ptr, Type::Ptr],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_weak_value", params: &[Type::Ptr], ret: Type::Ptr, safepoint: false, nothrow: true },
    Entry { name: "rt_weak_deref", params: &[Type::Ptr], ret: Type::Ptr, safepoint: false, nothrow: true },
    of_bytes("rt_bytes_resize", &[Type::Ptr, Type::I64], Type::Void),
    Entry { name: "rt_bytes_take", params: &[Type::Ptr, Type::Ptr], ret: Type::Void, safepoint: true, nothrow: false },
    of_bytes("rt_bytes_copy", &[Type::Ptr, Type::I64, Type::Ptr, Type::I64, Type::I64], Type::Void),
    of_bytes("rt_bytes_sort", &[Type::Ptr, Type::I32, Type::I64, Type::I64], Type::Void),
    of_bytes("rt_bytes_get_number", &[Type::Ptr, Type::I32, Type::I64, Type::I8], Type::F64),
    of_bytes("rt_bytes_set_number", &[Type::Ptr, Type::I32, Type::I64, Type::F64, Type::I8], Type::Void),
    Entry {
        name: "rt_bytes_get_bigint",
        params: &[Type::Ptr, Type::I32, Type::I64, Type::I8, Type::I8],
        ret: Type::BigInt,
        safepoint: true,
        nothrow: false,
    },
    of_bytes("rt_bytes_set_bigint", &[Type::Ptr, Type::I64, Type::BigInt, Type::I8], Type::Void),
    Entry {
        name: "rt_bytes_to_base64",
        params: &[Type::Ptr, Type::I64, Type::I64, Type::I8, Type::I8, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_bytes_to_hex",
        params: &[Type::Ptr, Type::I64, Type::I64, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    of_bytes("rt_bytes_from_base64", &[Type::Ptr, Type::Str, Type::I8, Type::I32], Type::I64),
    of_bytes("rt_bytes_from_hex", &[Type::Ptr, Type::Str], Type::I64),
    throwing("rt_bytes_to_encoded", &[Type::I32, Type::Ptr, Type::I64, Type::I64, Type::I8], Type::Str),
    of_bytes("rt_bytes_from_encoded", &[Type::I32, Type::Ptr, Type::Str], Type::I64),
    throwing("rt_bytes_check", &[Type::Ptr], Type::Void),
    of_bytes("rt_bytes_compare", &[Type::Ptr, Type::I64, Type::I64, Type::Ptr, Type::I64, Type::I64], Type::I32),
    of_bytes("rt_bytes_in_text", &[Type::Str], Type::I64),
    of_bytes("rt_bytes_index_of", &[Type::Ptr, Type::I64, Type::I64, Type::Ptr, Type::I64, Type::I64], Type::I64),
    of_bytes("rt_bytes_index_of_byte", &[Type::Ptr, Type::I64, Type::I64, Type::I8], Type::I64),
    of_bytes("rt_bytes_put_text", &[Type::Ptr, Type::I64, Type::Str], Type::Void),
    of_bytes("rt_bytes_same", &[Type::Ptr, Type::I64, Type::Ptr, Type::I64, Type::I64], Type::I8),
    throwing("rt_bytes_to_text", &[Type::Ptr, Type::I64, Type::I64, Type::I8, Type::I8], Type::Str),
    throwing("rt_crypto_run", &[Type::I32, Type::Ptr, Type::Ptr, Type::Ptr], Type::Void),
    of_bytes("rt_crypto_start", &[Type::Ptr, Type::I32, Type::Ptr, Type::Ptr, Type::Ptr], Type::Void),
    throwing("rt_crypto_hasher_new", &[Type::I32], Type::Ptr),
    of_bytes("rt_crypto_hasher_update", &[Type::Ptr, Type::Ptr, Type::I64, Type::I64], Type::Void),
    throwing("rt_crypto_hasher_digest", &[Type::Ptr, Type::Ptr], Type::Void),
    Entry {
        name: "rt_constant_copy",
        params: &[Type::Ptr, Type::Ptr],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_hash_secret", params: &[], ret: Type::I32, safepoint: false, nothrow: true },
    Entry { name: "rt_string_hash", params: &[Type::Str, Type::I32], ret: Type::I32, safepoint: false, nothrow: true },
    Entry { name: "rt_number_hash", params: &[Type::F64, Type::I32], ret: Type::I32, safepoint: false, nothrow: true },
    Entry { name: "rt_integer_hash", params: &[Type::I64, Type::I32], ret: Type::I32, safepoint: false, nothrow: true },
    Entry {
        name: "rt_hash_join",
        params: &[Type::I32, Type::I32, Type::I32],
        ret: Type::I32,
        safepoint: false,
        nothrow: true,
    },
    Entry {
        name: "rt_bigint_hash",
        params: &[Type::BigInt, Type::I32],
        ret: Type::I32,
        safepoint: false,
        nothrow: true,
    },
    Entry { name: "rt_symbol_new", params: &[Type::Ptr], ret: Type::Symbol, safepoint: true, nothrow: false },
    Entry { name: "rt_symbol_known", params: &[Type::I32], ret: Type::Symbol, safepoint: false, nothrow: true },
    Entry { name: "rt_symbol_convert_fail", params: &[Type::I32], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_object_hash", params: &[Type::Ptr], ret: Type::I32, safepoint: false, nothrow: true },
    Entry { name: "rt_dynamic_find", params: &[Type::Ptr, Type::Str], ret: Type::I64, safepoint: false, nothrow: true },
    Entry { name: "rt_dynamic_keys", params: &[Type::Ptr], ret: Type::Ptr, safepoint: false, nothrow: true },
    Entry { name: "rt_dynamic_values", params: &[Type::Ptr], ret: Type::Ptr, safepoint: false, nothrow: true },
    Entry {
        name: "rt_error_suppress",
        params: &[Type::Ptr, Type::Ptr],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_clone_list", params: &[Type::Ptr, Type::Ptr], ret: Type::Ptr, safepoint: true, nothrow: false },
    of_numbers("rt_task_context", &[], Type::I64),
    throwing("rt_value_key", &[Type::Ptr], Type::Str),
    of_numbers("rt_value_size", &[Type::Ptr], Type::I64),
    of_numbers("rt_task_context_set", &[Type::I64], Type::I64),
    of_numbers("rt_core_id", &[], Type::I32),
    of_numbers("rt_core_count", &[], Type::I32),
    of_numbers("rt_core_kind", &[Type::Ptr], Type::I32),
    of_numbers("rt_core_next", &[], Type::I32),
    of_numbers("rt_core_asked", &[Type::I32], Type::Void),
    of_numbers("rt_core_wait", &[Type::Ptr], Type::Void),
    Entry { name: "rt_core_send", params: &[Type::Ptr, Type::I32], ret: Type::Ptr, safepoint: true, nothrow: false },
    Entry { name: "rt_core_take", params: &[Type::Ptr], ret: Type::Ptr, safepoint: true, nothrow: false },
    of_numbers("rt_log_change", &[Type::Str], Type::Void),
    of_numbers("rt_log_write", &[Type::Str], Type::Void),
    of_numbers("rt_log_dropped", &[], Type::I64),
    of_numbers("rt_log_fatal", &[Type::Str], Type::Void),
    Entry {
        name: "rt_log_open",
        params: &[Type::Str, Type::I8, Type::I64, Type::I32, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_program_setting",
        params: &[Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    of_numbers("rt_console_write", &[Type::Str, Type::I8], Type::Void),
    of_numbers("rt_console_time", &[], Type::F64),
    of_numbers("rt_timer_new", &[], Type::I64),
    of_numbers("rt_timer_is_live", &[Type::I64], Type::I8),
    of_numbers("rt_timer_clear", &[Type::I64], Type::Void),
    of_numbers("rt_timer_wait", &[Type::Ptr, Type::I64, Type::I64], Type::Void),
    of_numbers("rt_ffi_wait", &[Type::Ptr, Type::I64], Type::Void),
    Entry { name: "rt_ffi_finish", params: &[Type::I64, Type::I8], ret: Type::Ptr, safepoint: true, nothrow: false },
    Entry { name: "rt_error_stack", params: &[Type::Ptr], ret: Type::Str, safepoint: true, nothrow: false },
    Entry { name: "rt_error_stack_limit", params: &[], ret: Type::I32, safepoint: false, nothrow: true },
    Entry { name: "rt_error_set_stack_limit", params: &[Type::I32], ret: Type::Void, safepoint: false, nothrow: true },
    Entry { name: "rt_string_buffer_new", params: &[Type::I8], ret: Type::Ptr, safepoint: true, nothrow: false },
    Entry {
        name: "rt_string_buffer_append",
        params: &[Type::Ptr, Type::Str],
        ret: Type::Void,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_buffer_finish",
        params: &[Type::Ptr, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_string_build",
        params: &[Type::Ptr, Type::Str, Type::I8],
        ret: Type::Ptr,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_string_built", params: &[Type::Ptr, Type::I8], ret: Type::Str, safepoint: true, nothrow: false },
    Entry { name: "rt_json_string", params: &[Type::Ptr, Type::Str], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_json_number", params: &[Type::Ptr, Type::F64], ret: Type::Void, safepoint: true, nothrow: false },
    Entry {
        name: "rt_json_integer",
        params: &[Type::Ptr, Type::I64, Type::I8],
        ret: Type::Void,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_json_key", params: &[Type::Ptr, Type::Str], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_json_enter", params: &[Type::Ptr, Type::Ptr], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_json_leave", params: &[Type::Ptr], ret: Type::Void, safepoint: false, nothrow: true },
    Entry { name: "rt_json_bigint_fail", params: &[], ret: Type::Void, safepoint: true, nothrow: false },
    Entry {
        name: "rt_json_indent",
        params: &[Type::Str, Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_json_element",
        params: &[Type::Ptr, Type::I64, Type::Ptr],
        ret: Type::Void,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_json_object",
        params: &[Type::Ptr, Type::Ptr, Type::Ptr],
        ret: Type::Void,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_json_parse", params: &[Type::Str, Type::Ptr], ret: Type::Void, safepoint: true, nothrow: false },
    of_numbers("rt_json_read_back", &[Type::Ptr, Type::I64, Type::I64], Type::Void),
    throwing("rt_json_read_decimal", &[Type::Str, Type::Ptr], Type::Decimal),
    throwing("rt_json_read_end", &[Type::Str, Type::Ptr], Type::Void),
    throwing("rt_json_read_enter", &[Type::Str, Type::Ptr], Type::Void),
    throwing("rt_json_read_integer", &[Type::Str, Type::Ptr, Type::I32, Type::I8], Type::I64),
    throwing("rt_json_read_is_decimal", &[Type::Str, Type::Ptr], Type::I64),
    throwing("rt_json_read_key", &[Type::Str, Type::Ptr, Type::I8], Type::Str),
    throwing("rt_json_read_more", &[Type::Str, Type::Ptr], Type::I64),
    throwing("rt_json_read_next", &[Type::Str, Type::Ptr], Type::I64),
    throwing("rt_json_read_open", &[Type::Str, Type::Ptr], Type::Void),
    throwing("rt_json_read_paths", &[Type::Str, Type::Ptr, Type::Ptr, Type::I8], Type::Ptr),
    throwing("rt_json_read_place", &[Type::Str, Type::Ptr, Type::Str], Type::I64),
    throwing("rt_json_read_raw", &[Type::Str, Type::Ptr, Type::I8], Type::Str),
    throwing("rt_json_read_scalar", &[Type::Str, Type::Ptr], Type::I64),
    throwing("rt_json_read_skip", &[Type::Str, Type::Ptr], Type::Void),
    throwing("rt_json_read_text", &[Type::Str, Type::Ptr, Type::I8], Type::Str),
    throwing("rt_json_read_unique", &[Type::Str, Type::Ptr, Type::I8], Type::Str),
    throwing("rt_json_read_unknown", &[Type::Str, Type::Ptr, Type::Ptr], Type::Void),
    Entry { name: "rt_list_length", params: &[Type::Ptr], ret: Type::I64, safepoint: false, nothrow: true },
    Entry { name: "rt_unknown_list", params: &[Type::Ptr], ret: Type::Ptr, safepoint: true, nothrow: false },
    Entry {
        name: "rt_promise_adopt",
        params: &[Type::Ptr, Type::Ptr],
        ret: Type::Void,
        safepoint: false,
        nothrow: true,
    },
    Entry { name: "rt_promise_followers", params: &[Type::Ptr], ret: Type::Ptr, safepoint: false, nothrow: true },
    Entry { name: "rt_value_is_array", params: &[Type::Ptr], ret: Type::I8, safepoint: false, nothrow: true },
    Entry { name: "rt_array_lock", params: &[Type::Ptr], ret: Type::Void, safepoint: false, nothrow: true },
    Entry { name: "rt_array_write_check", params: &[Type::Ptr], ret: Type::Ptr, safepoint: true, nothrow: false },
    Entry { name: "rt_object_freeze", params: &[Type::Ptr], ret: Type::Void, safepoint: false, nothrow: true },
    Entry { name: "rt_object_is_frozen", params: &[Type::Ptr], ret: Type::I8, safepoint: false, nothrow: true },
    Entry { name: "rt_property_type_fail", params: &[Type::Str], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_cast_fail", params: &[Type::Str], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_group_fail", params: &[Type::I64], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_tdz_fail", params: &[Type::Str], ret: Type::Void, safepoint: true, nothrow: false },
    Entry {
        name: "rt_index_gap_fail",
        params: &[Type::I64, Type::I64],
        ret: Type::Void,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_null_assertion_fail", params: &[], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_stack_check", params: &[], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_error_capture", params: &[Type::Ptr], ret: Type::Void, safepoint: true, nothrow: true },
];

/// Whether `op` can throw.
pub(crate) fn can_throw(op: &Op) -> bool {
    match op {
        Op::CallRuntime { function, .. } => ENTRIES
            .iter()
            .find(|e| e.name == function)
            .map_or_else(|| function.starts_with(rtc_analysis::natives::SHIMS), |e| !e.nothrow),
        op => op.may_throw(),
    }
}

/// Declares the runtime function `name` in `module`, once, and gives the type of its result.
///
/// # Panics
///
/// When the table has no such function: a defect of the lowering.
pub(crate) fn declare(module: &mut Module, name: &str) -> Type {
    let entry = ENTRIES.iter().find(|e| e.name == name).expect("a function of the table");
    if module.runtime_function(name).is_none() {
        module.runtime.push(RuntimeFunction {
            name: name.to_owned(),
            signature: Signature::new(entry.params.to_vec(), entry.ret.clone()),
            safepoint: entry.safepoint,
            nothrow: entry.nothrow,
        });
    }
    entry.ret.clone()
}

/// The parameters and the result of the runtime function that `name`, a function of `std/lang/native.ts`, is:
/// `stringSlice` is `rt_string_slice`.
pub(crate) fn native(name: &str) -> Option<(&'static str, &'static [Type])> {
    let snake = name.chars().fold("rt_".to_owned(), |mut snake, c| {
        if c.is_ascii_uppercase() {
            snake.push('_');
        }
        snake.push(c.to_ascii_lowercase());
        snake
    });
    ENTRIES.iter().find(|entry| entry.name == snake).map(|entry| (entry.name, entry.params))
}

/// Whether the integer that the runtime function `name` gives is one for the program too, and not a number.
pub(crate) fn gives_integers(name: &str) -> bool {
    let of_bytes = [
        "rt_bytes_from_encoded",
        "rt_bytes_compare",
        "rt_bytes_in_text",
        "rt_bytes_index_of",
        "rt_bytes_index_of_byte",
    ];
    let of_modules = [
        "rt_fs_module",
        "rt_http_client_module",
        "rt_lifecycle_module",
        "rt_mail_module",
        "rt_nats_module",
        "rt_net_module",
        "rt_redis_module",
        "rt_request_module",
        "rt_social_module",
        "rt_sql_module",
        "rt_storage_module",
        "rt_telemetry_module",
    ];
    let of_calls = ["rt_call_new", "rt_call_number", "rt_bigint_low"];
    let of_module = ["rt_core_", "rt_decimal_", "rt_json_read_", "rt_task_", "rt_time_", "rt_value_", "rt_zone_"]
        .iter()
        .any(|module| name.starts_with(module));
    of_module || of_modules.contains(&name) || of_calls.contains(&name) || of_bytes.contains(&name)
}

/// Whether the array that the runtime function `name` gives is one of numbers; the others are of strings.
pub(crate) fn gives_numbers(name: &str) -> bool {
    matches!(name, "rt_regex_matches" | "rt_regex_split" | "rt_url_places")
}

#[cfg(test)]
mod tests {
    use super::ENTRIES;

    /// The functions over bytes that are operations of the IR.
    const IR_BYTES: [&str; 4] = ["bytesNew", "bytesLength", "bytesLoad", "bytesStore"];

    #[test]
    fn the_functions_of_the_core_over_strings_and_numbers_are_functions_of_the_runtime() {
        let declared = include_str!("../../../std/lang/native.ts");
        let names =
            declared.lines().filter_map(|line| line.strip_prefix("export declare function ")?.split(['(', '<']).next());
        let is_runtime = |name: &&str| {
            let of_ir = crate::math::OPERATIONS.contains(name) || IR_BYTES.contains(name);
            ["bigint", "bytes", "date", "json", "string", "number", "math"].iter().any(|kind| name.starts_with(kind))
                && !of_ir
        };
        let functions: Vec<&str> = names.filter(is_runtime).collect();
        assert_eq!(functions.len(), 80);
        let unknown: Vec<&&str> = functions.iter().filter(|name| super::native(name).is_none()).collect();
        assert!(unknown.is_empty(), "{unknown:?}");
    }

    #[test]
    fn a_function_throws_when_its_contract_lets_an_exception_out() {
        const CONTRACTS: [&str; 22] = [
            include_str!("../../../specs/010-abi-and-values/contracts/api-native-modules.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-bytes.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-calls.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-cores.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-crypto.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-decimal.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-globals.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-hashes.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-logs.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-numbers.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-strings.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-symbols.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-text.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-time.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-turns.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-web.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-weak-cells.md"),
            include_str!("../../../specs/026-rt-json/contracts/api-rt-abi-json.md"),
            include_str!("../../../specs/060-ffi/contracts/ffi-calls.md"),
            include_str!("../../../specs/039-rt-cli-config/contracts/api-process.md"),
            include_str!("../../../specs/055-rt-test-and-bench/contracts/api-test-process.md"),
        ];
        for entry in ENTRIES {
            let mut lines = CONTRACTS.iter().flat_map(|contract| contract.lines());
            let line = lines.find(|line| line.contains(&format!("fn {}(", entry.name)));
            let line = line.expect("a function of the contract");
            assert_eq!(entry.nothrow, !line.contains("\"C-unwind\""), "{}", entry.name);
        }
    }
}
