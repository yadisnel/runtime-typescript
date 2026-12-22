"""Prints the values of rt programs in lldb as TypeScript writes them.

`rt debug --lldb` loads it. By hand: `command script import <toolchain>/debug/rt_lldb.py`. The types come from the DWARF
that the compiler writes (017 contracts/dwarf.md) and the objects are those of 010 contracts/layouts.md.
"""

import json

import lldb

NULL = 0
UNDEFINED = 8
UNITS = {NULL: "null", UNDEFINED: "undefined"}
PROMISE_STATES = ["pending", "fulfilled", "rejected"]
CATEGORY = "rt"
MOST_BYTES = 1024
LIMBS_NEGATIVE = 8
LIMBS_COUNT = 12
LIMBS_START = 16

STRING = r"^string \*$"
ARRAY = r"^.*\[\] \*$"
OBJECT = r"^[^*]* \*$"
CLOSURE = r"^\(.*\) => .*$"
PROMISE = r"^Promise<.*>$"
UNION = r"^.* \| .*$"


def read(value, address, size):
    """`size` bytes of the program, or nothing when they cannot be read."""
    if size == 0:
        return b""
    error = lldb.SBError()
    target = value.GetTarget()
    found = target.ReadMemory(lldb.SBAddress(address, target), size, error)
    return found if error.Success() and found else None


def number(value, address, size):
    found = read(value, address, size)
    return None if found is None else int.from_bytes(found, "little")


def text(value, address):
    """The string object at `address`, quoted; empty when it cannot be read, since lldb prints a None."""
    length = number(value, address + 8, 4)
    if length is None:
        return ""
    found = read(value, address + 32, min(length, MOST_BYTES))
    if found is None:
        return ""
    return json.dumps(found.decode("utf-8", "replace"), ensure_ascii=False) + ("..." if length > MOST_BYTES else "")


def raw(value):
    return value.GetNonSyntheticValue()


def string_summary(value, _state):
    address = raw(value).GetValueAsUnsigned()
    return UNITS.get(address) or text(value, address)


def array_summary(value, _state):
    address = raw(value).GetValueAsUnsigned()
    if address in UNITS:
        return UNITS[address]
    length = number(value, address + 8, 8)
    return "" if length is None else f"length {length}"


def object_summary(value, _state):
    """`null` and `undefined`; lldb prints the address of an object, and `p *user` its fields."""
    return UNITS.get(raw(value).GetValueAsUnsigned(), "")


def unit_summary(value, _state):
    return raw(value).GetType().GetName()


def bigint_summary(value, _state):
    word = raw(value).GetValueAsUnsigned()
    if word & 1:
        return f"{(word if word < 1 << 63 else word - (1 << 64)) >> 2}n"
    negative = number(value, word + LIMBS_NEGATIVE, 4)
    count = number(value, word + LIMBS_COUNT, 4)
    magnitude = None if count is None else number(value, word + LIMBS_START, count * 8)
    if magnitude is None:
        return ""
    return f"{-magnitude if negative else magnitude}n"


def closure_summary(value, _state):
    code = raw(value).GetChildMemberWithName("code").GetValueAsUnsigned()
    symbol = value.GetTarget().ResolveLoadAddress(code).GetSymbol()
    return f"function {symbol.GetName()}" if symbol.IsValid() else f"function at {code:#x}"


def promise_summary(value, _state):
    state = raw(value).GetChildMemberWithName("state").GetValueAsUnsigned()
    if state >= len(PROMISE_STATES):
        return f"state {state}"
    return PROMISE_STATES[state]


def union_summary(value, _state):
    """The member that a union with a tag holds. One without a tag is an address, or the value of its only member."""
    union = raw(value)
    tag = union.GetChildMemberWithName("tag")
    if not tag.IsValid():
        return UNITS.get(union.GetValueAsUnsigned(len(UNITS)), "")
    name = tag.GetValue()
    if name in UNITS.values():
        return name
    held = union.GetChildMemberWithName("value")
    if held.GetType().GetCanonicalType().GetTypeClass() == lldb.eTypeClassUnion:
        held = held.GetChildAtIndex(tag.GetValueAsUnsigned())
    return held.GetSummary() or held.GetValue() or ""


class ArrayElements:
    """The elements of an array as its children."""

    def __init__(self, value, _state):
        self.value = value
        self.length = 0
        self.elements = None
        self.update()

    def update(self):
        self.length = 0
        if raw(self.value).GetValueAsUnsigned() not in UNITS:
            self.length = self.value.GetChildMemberWithName("length").GetValueAsUnsigned()
            self.elements = self.value.GetChildMemberWithName("elements")
        return False

    def num_children(self):
        return self.length

    def has_children(self):
        return self.length > 0

    def get_child_index(self, name):
        try:
            return int(name.strip("[]"))
        except ValueError:
            return -1

    def get_child_at_index(self, index):
        if not 0 <= index < self.length:
            return None
        kind = self.elements.GetType().GetPointeeType()
        address = self.elements.GetValueAsUnsigned() + index * kind.GetByteSize()
        return self.value.CreateValueFromAddress(f"[{index}]", address, kind)


def __lldb_init_module(debugger, _state):
    """Adds the summaries; of two that take a type, lldb uses the last one."""
    summaries = [
        (OBJECT, object_summary),
        (UNION, union_summary),
        (STRING, string_summary),
        (ARRAY, array_summary),
        (r"^(null|undefined)$", unit_summary),
        (r"^bigint$", bigint_summary),
        (PROMISE, promise_summary),
        (CLOSURE, closure_summary),
    ]
    for pattern, summary in summaries:
        debugger.HandleCommand(
            f'type summary add -w {CATEGORY} -e -x "{pattern}" -F {__name__}.{summary.__name__}'
        )
    debugger.HandleCommand(f'type synthetic add -w {CATEGORY} -x "{ARRAY}" -l {__name__}.ArrayElements')
    debugger.HandleCommand(f"type category enable {CATEGORY}")
