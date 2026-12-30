# Contract: type diagnostic codes

Each code maps to the official error numbers it corresponds to. The full table lives in
`crates/rtc-types/src/codes.rs`; this list is its current content and a test keeps both equal.

| Code | Official numbers | Meaning |
| --- | --- | --- |
| `type::not-assignable` | 2322, 2345, 2741, 2739, 2740, 2420, 2416, 2430, 2820, 4104, 2412, 2418, 2375, 2379, 2559, 2684 | A value of type A where B is expected |
| `type::no-property` | 2339, 2551, 2576 | The type has no such property |
| `type::possibly-undefined` | 2532, 18048, 2533, 18049, 18050, 2722, 2723 | The value may be `undefined`, or `null` and `undefined` |
| `type::possibly-null` | 2531, 18047, 18050, 2721 | The value may be `null` |
| `type::not-callable` | 2349, 6234 | The value is not a function |
| `type::wrong-arity` | 2554, 2555 | Wrong number of arguments |
| `type::no-overload` | 2769 | No overload matches |
| `type::excess-property` | 2353 | Object literal has an unknown property |
| `type::implicit-any` | 7006, 7005, 7031, 7008, 7010, 7019, 7032, 7057, 7015, 7033, 7034, 7039, 7053 | A parameter, binding, member or return has no type |
| `type::unassigned` | 2454 | Used before being assigned |
| `type::not-all-paths-return` | 7030, 2366, 2355 | A path does not return |
| `type::readonly` | 2540, 2542 | Assignment to a readonly member |
| `type::private` | 2341, 18013, 2445, 2446 | Access to a private or protected member |
| `type::abstract` | 2511, 2515 | Abstract class or member misuse |
| `type::uninitialized` | 2564 | A field with no initializer and no assignment in the constructor |
| `type::override` | 4114, 4113, 4115, 4112 | `override` missing or wrong |
| `type::circular` | 2456, 2502 | Circular type reference |
| `type::too-complex` | 2590 | Union too large |
| `type::unknown-name` | 2304, 2552, 2591, 2690, 2693, 2749 | Name not found |
| `type::duplicate` | 2300, 2451, 2323, 2393, 2528, 2717, 1117, 1118, 1119, 2567 | Duplicate identifier or default export |
| `type::comparison` | 2367, 2678 | Comparison that is always false |
| `type::fallthrough` | 7029 | A `case` clause falls through to the next |
| `type::await-non-promise` | 1308, 2801 | `await` misuse |
| `type::jsx` | 2604, 2786, 2769 | Invalid JSX element or props |
| `type::not-hashable` | none | A key of `HashMap` or `HashSet` whose type does not say when two are the same; an error of rt |
| `type::option-undefined` | none | An `Option` of `rt:result` whose value could only be `undefined`; an error of rt |
| `type::other` | any other | The official message, for rare errors |
