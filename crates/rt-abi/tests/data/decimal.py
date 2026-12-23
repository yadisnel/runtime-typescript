"""Writes decimal.tsv: operations on random decimals with the results that the integers of Python give.

    python3 -I decimal.py > decimal.tsv

Each line has an operation, its arguments and its result. A value is `±coefficient/scale`, a mode is its place in
`Rounding::ALL`, a number is the bits of an `f64`, and an error is the name of a `DecimalError`.
"""

import random
import struct
from fractions import Fraction

DIGITS = 28
MODES = range(7)
HALF_EVEN, HALF_UP, HALF_DOWN, UP, DOWN, CEIL, FLOOR = MODES
ROWS_OF_EACH = 260
SCALES = [0, 1, 2, 3, 10, 27, 28]
source = random.Random(28)


def text(value):
    coefficient, scale = value
    return f"{coefficient}/{scale}"


def fraction(value):
    return Fraction(value[0], 10 ** value[1])


def rounded(exact, scale, mode):
    """The coefficient of `exact` rounded to `scale` digits after the point."""
    size, unit = abs(exact.numerator) * 10**scale, exact.denominator
    whole, rest = divmod(size, unit)
    grows = {
        HALF_EVEN: 2 * rest > unit or (2 * rest == unit and whole % 2 == 1),
        HALF_UP: 2 * rest >= unit,
        HALF_DOWN: 2 * rest > unit,
        UP: rest > 0,
        DOWN: False,
        CEIL: rest > 0 and exact > 0,
        FLOOR: rest > 0 and exact < 0,
    }[mode]
    whole += grows
    return -whole if exact < 0 else whole


def fitting(coefficient, scale):
    """The value without the zeros at the end that do not fit."""
    while abs(coefficient) >= 10**DIGITS or scale > DIGITS:
        if coefficient % 10 or scale == 0:
            return "Range"
        coefficient, scale = coefficient // 10, scale - 1
    return text((coefficient, scale))


def kept(coefficient, scale):
    return text((coefficient, scale)) if abs(coefficient) < 10**DIGITS else "Range"


def exact(value, scale):
    return fitting(int(value * 10**scale), scale)


def divided(a, b, mode):
    """The quotient with as many digits as fit and no zeros at the end."""
    quotient = fraction(a) / fraction(b)
    fits = (scale for scale in range(DIGITS, -1, -1) if abs(rounded(quotient, scale, DOWN)) < 10**DIGITS)
    scale = next(fits, None)
    if scale is None:
        return "Range"
    coefficient = rounded(quotient, scale, mode)
    while scale > 0 and coefficient % 10 == 0:
        coefficient, scale = coefficient // 10, scale - 1
    return kept(coefficient, scale)


def value():
    digits = source.choice([1, 2, 5, 14, 15, 27, 28, 28])
    size = source.choice([
        source.randrange(10**digits), 10 ** source.randrange(digits), 10**digits - 1, source.randrange(50), 0,
    ])
    return (source.choice([-size, size]), source.choice([0, 0, 1, 2, 2, 5, 14, 27, 28]))


def number():
    return source.choice([
        source.uniform(-1000, 1000),
        source.uniform(-1, 1) * 10.0 ** source.randrange(-30, 30),
        source.randrange(-999, 999) / 8,
        0.0, -0.0, 5e-324, 2.0 ** source.randrange(100), float("nan"), float("inf"), float("-inf"),
    ])


def row(operation):
    a, b, scale, mode = value(), value(), source.choice(SCALES), source.choice(MODES)
    x, y = fraction(a), fraction(b)
    most = max(a[1], b[1])
    if operation == "add":
        return [text(a), text(b), exact(x + y, most)]
    if operation == "multiply":
        return [text(a), text(b), fitting(a[0] * b[0], a[1] + b[1])]
    if operation == "compare":
        return [text(a), text(b), (x > y) - (x < y)]
    if operation == "remainder":
        return [text(a), text(b), "DivisionByZero" if y == 0 else exact(x - y * rounded(x / y, 0, DOWN), most)]
    if operation == "divide":
        return [text(a), text(b), mode, "DivisionByZero" if y == 0 else divided(a, b, mode)]
    if operation == "divide_to":
        return [text(a), text(b), scale, mode,
                "DivisionByZero" if y == 0 else kept(rounded(x / y, scale, mode), scale)]
    if operation == "round":
        return [text(a), scale, mode, kept(rounded(x, scale, mode), scale) if scale < a[1] else text(a)]
    if operation == "with_scale":
        whole = x * 10**scale
        return [text(a), scale, kept(int(whole), scale) if whole.denominator == 1 else "Range"]
    if operation == "to_long":
        long = rounded(x, 0, mode)
        return [text(a), mode, long if -(2**63) <= long < 2**63 else "Range"]
    if operation == "to_number":
        return [text(a), struct.unpack("<Q", struct.pack("<d", float(x)))[0]]
    given = number()
    bits = struct.unpack("<Q", struct.pack("<d", given))[0]
    is_finite = given - given == 0
    return [bits, scale, mode, kept(rounded(Fraction(given), scale, mode), scale) if is_finite else "NotFinite"]


OPERATIONS = [
    "add", "multiply", "compare", "remainder", "divide", "divide_to", "round", "with_scale", "to_long", "to_number",
    "from_number",
]
for name in OPERATIONS:
    for _ in range(ROWS_OF_EACH):
        print(name, *row(name), sep="\t")
