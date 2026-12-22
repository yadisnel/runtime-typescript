//! The results of Node 24.14 for the functions of `Math`, in `node.txt`: a line has the function, the bits of its
//! arguments and those of its result, `nan` for any NaN. `Math.pow` differs on purpose from the C function for a base
//! of 1 or −1, so its lines are read by `rt-jsnum`'s rule.

/// How far a result may be from the one of Node, in units of the last place: what the errors of the two add up to.
fn tolerance(name: &str) -> u64 {
    match name {
        "tanh" => 3,
        "hypot" | "log10" | "sinh" => 2,
        _ => 1,
    }
}

/// A function of one number.
type Function = fn(f64) -> f64;

fn bits(word: &str) -> u64 {
    u64::from_str_radix(word, 16).expect("a word in base 16")
}

fn computed(name: &str, arguments: &[f64]) -> f64 {
    let functions: [(&str, Function); 19] = [
        ("acos", rt_libm::acos),
        ("acosh", rt_libm::acosh),
        ("asin", rt_libm::asin),
        ("asinh", rt_libm::asinh),
        ("atan", rt_libm::atan),
        ("atanh", rt_libm::atanh),
        ("cbrt", rt_libm::cbrt),
        ("cos", rt_libm::cos),
        ("cosh", rt_libm::cosh),
        ("exp", rt_libm::exp),
        ("expm1", rt_libm::expm1),
        ("log", rt_libm::log),
        ("log10", rt_libm::log10),
        ("log1p", rt_libm::log1p),
        ("log2", rt_libm::log2),
        ("sin", rt_libm::sin),
        ("sinh", rt_libm::sinh),
        ("tan", rt_libm::tan),
        ("tanh", rt_libm::tanh),
    ];
    match *arguments {
        [x] => functions.iter().find(|(known, _)| *known == name).expect("a known function").1(x),
        [y, x] if name == "atan2" => rt_libm::atan2(y, x),
        [x, y] if name == "hypot" => rt_libm::hypot(x, y),
        [x, y] if name == "pow" => rt_libm::pow(x, y),
        _ => panic!("{name} of {arguments:?}"),
    }
}

/// Whether a call of `Math.pow` is one of those ECMAScript gives a NaN for and C a 1.
fn is_nan_of_ecmascript(name: &str, arguments: &[f64]) -> bool {
    matches!(*arguments, [x, y] if name == "pow" && x.abs() == 1.0 && !y.is_finite())
}

#[test]
fn every_function_gives_what_node_gives() {
    let mut checked = 0;
    for line in include_str!("node.txt").lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let (name, expected) = (words[0], words[words.len() - 1]);
        let arguments: Vec<f64> = words[1..words.len() - 1].iter().map(|word| f64::from_bits(bits(word))).collect();
        if is_nan_of_ecmascript(name, &arguments) {
            continue;
        }
        let value = computed(name, &arguments);
        checked += 1;
        if expected == "nan" {
            assert!(value.is_nan(), "{line}: {value}");
            continue;
        }
        let distance = value.to_bits().abs_diff(bits(expected));
        assert!(!value.is_nan() && distance <= tolerance(name), "{line}: {value}, {distance} units away");
    }
    assert!(checked > 2000, "{checked} lines");
}
