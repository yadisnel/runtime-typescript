"""Prints the values of rt programs in gdb as TypeScript writes them.

`rt debug` loads it. By hand: `source <toolchain>/debug/rt_gdb.py`. The types come from the DWARF that the compiler writes
(contracts/dwarf.md) and the objects are those of contracts/layouts.md.
"""

import json

import gdb
import gdb.printing

NULL = 0
UNDEFINED = 8
UNITS = {NULL: "null", UNDEFINED: "undefined"}
STRING_FIELDS = ["byteLength", "length", "flags", "bytes"]
ARRAY_FIELDS = ["length", "capacity", "elements"]
CLOSURE_FIELDS = ["code", "environment"]
PROMISE_STATES = ["pending", "fulfilled", "rejected"]
LIMBS_NEGATIVE = 8
LIMBS_COUNT = 12
LIMBS_START = 16
ANY_OBJECT = "object"
STRING_KIND = 2
ARRAY_KIND = 3
POINTERS_KIND = 7
NUMBERS = {}


def number_at(address, size=4):
    return int.from_bytes(gdb.selected_inferior().read_memory(address, size), "little")


def numbers():
    """The names of the types of the program by the number in the header of their objects."""
    program = gdb.current_progspace().filename
    if program not in NUMBERS:
        try:
            fields = gdb.lookup_type("enum rt_types").fields()
        except gdb.error:
            fields = []
        NUMBERS[program] = {field.enumval: field.name for field in fields}
    return NUMBERS[program]


def is_known(address):
    """Whether the object at `address` is what its number says: other arrays of the runtime have that of `string[]`."""
    if number_at(address) != ARRAY_KIND:
        return True
    elements = number_at(address + 24, 8)
    return elements != 0 and number_at(elements + 8) == POINTERS_KIND


def real(value):
    """`value`, the address of an object of any type, as one of the type in its header; None when it has none."""
    address = int(value)
    if address in UNITS:
        return None
    try:
        name = numbers().get(number_at(address))
        if name is None or not is_known(address):
            return None
        return value.cast(gdb.lookup_type(name).strip_typedefs())
    except gdb.error:
        return None


def is_any_object(kind):
    """Whether `kind` is the type of an address of an object of any type."""
    kind = kind.strip_typedefs()
    return kind.code == gdb.TYPE_CODE_PTR and kind.target().strip_typedefs().name == ANY_OBJECT


def field_names(kind):
    return [field.name for field in kind.fields()]


def limit(name, default):
    """A limit of `set print`; None when there is none."""
    try:
        value = gdb.parameter(name)
    except RuntimeError:
        return default
    return value or None


def characters_limit():
    """The characters of a text to print. gdb 14 gave them a limit apart from the one of the elements."""
    try:
        value = gdb.parameter("print characters")
    except RuntimeError:
        value = "elements"
    return limit("print elements", 200) if value in ("elements", -1) else value or None


def text(address):
    """The string object at `address`, quoted, up to the limit of gdb."""
    memory = gdb.selected_inferior()
    length = int.from_bytes(memory.read_memory(address + 8, 4), "little")
    most = characters_limit()
    # A character takes 4 bytes at most.
    size = length if most is None else min(length, most * 4)
    whole = bytes(memory.read_memory(address + 32, size)).decode("utf-8", "replace")
    shown = whole if most is None else whole[:most]
    cut = size < length or len(shown) < len(whole)
    return json.dumps(shown, ensure_ascii=False) + ("..." if cut else "")


def big_integer(word):
    """The number that the word of a `bigint` has: in the word itself, or in the limbs it points to."""
    if word & 1:
        return (word if word < 1 << 63 else word - (1 << 64)) >> 2
    memory = gdb.selected_inferior()
    negative = int.from_bytes(memory.read_memory(word + LIMBS_NEGATIVE, 4), "little")
    count = int.from_bytes(memory.read_memory(word + LIMBS_COUNT, 4), "little")
    magnitude = int.from_bytes(memory.read_memory(word + LIMBS_START, count * 8), "little")
    return -magnitude if negative else magnitude


class Text:
    """A value that is only a text."""

    def __init__(self, shown):
        self.shown = shown

    def to_string(self):
        return self.shown


class String:
    """A string that memory has."""

    def __init__(self, value):
        self.value = value

    def to_string(self):
        return text(int(self.value))


class BigInteger:
    """A `bigint`."""

    def __init__(self, value):
        self.value = value

    def to_string(self):
        return f"{big_integer(int(self.value) & (1 << 64) - 1)}n"


class Array:
    """An array with its length and its elements."""

    def __init__(self, value):
        self.value = value.dereference()

    def to_string(self):
        return f"{self.value.type.name} of length {int(self.value['length'])}"

    def children(self):
        elements = self.value["elements"]
        for index in range(int(self.value["length"])):
            yield str(index), elements[index]

    def display_hint(self):
        return "array"


class Object:
    """The fields of an object that are present."""

    def __init__(self, value):
        self.value = value

    def to_string(self):
        return self.value.type.name

    def children(self):
        names = set(field_names(self.value.type))
        for name in field_names(self.value.type):
            of_presence = name.endswith("?") and name[:-1] in names
            if of_presence or f"{name}?" in names and not self.value[f"{name}?"]:
                continue
            yield name, self.value[name]


class AnyObject:
    """The fields of an object of the type that its header says."""

    def __init__(self, value):
        self.value = value

    def to_string(self):
        return self.value.type.name

    def children(self):
        return Object(self.value).children()


class Union:
    """The member that a union with a tag holds."""

    def __init__(self, value):
        self.value = value

    def to_string(self):
        name = str(self.value["tag"])
        if name in UNITS.values():
            return name
        held = self.value["value"]
        if held.type.strip_typedefs().code == gdb.TYPE_CODE_UNION:
            held = held[held.type.strip_typedefs().fields()[int(self.value["tag"])]]
        return held.format_string()


class Promise:
    """A promise and what it was settled with."""

    def __init__(self, value):
        self.value = value

    def state(self):
        state = int(self.value["state"])
        return PROMISE_STATES[state] if state < len(PROMISE_STATES) else f"state {state}"

    def to_string(self):
        return f"{self.value.type.name} {self.state()}"

    def children(self):
        names = field_names(self.value.type)
        shown = {"fulfilled": "value", "rejected": "reason"}.get(self.state())
        if shown in names:
            yield shown, self.value[shown]


class Closure:
    """A function, by its name."""

    def __init__(self, value):
        self.value = value

    def to_string(self):
        code = int(self.value["code"])
        block = gdb.block_for_pc(code)
        while block is not None and block.function is None:
            block = block.superblock
        return f"function {block.function.name}" if block is not None else f"function at {code:#x}"


def of_pointer(value):
    """The printer of an address; gdb prints that of an object, and `p *user` its fields."""
    target = value.type.strip_typedefs().target().strip_typedefs()
    if target.code != gdb.TYPE_CODE_STRUCT or target.name is None:
        return None
    is_string = target.name == "string" and field_names(target) == STRING_FIELDS
    is_array = target.name.endswith("[]") and field_names(target) == ARRAY_FIELDS
    if int(value) in UNITS:
        return Text(UNITS[int(value)])
    if target.name == ANY_OBJECT:
        found = real(value)
        if found is None:
            return None
        return of_pointer(found) or Text(f"({found.type.target().name} *) {int(found):#x}")
    if is_string:
        return String(value)
    return Array(value) if is_array else None


def of_structure(value, kind):
    names = field_names(kind)
    if kind.name == ANY_OBJECT and value.address is not None:
        found = real(value.address)
        return None if found is None else of_pointer(found) or AnyObject(found.dereference())
    if names == ["tag", "value"] or names == ["tag"]:
        return Union(value)
    if names == CLOSURE_FIELDS and "=>" in (kind.name or ""):
        return Closure(value)
    if names[:2] == ["state", "reason"] and (kind.name or "").startswith("Promise<"):
        return Promise(value)
    if any(name.endswith("?") for name in names if name):
        return Object(value)
    return None


def of_named(value):
    """The printer of the types that the DWARF names with a typedef."""
    kind = value.type
    while kind.code == gdb.TYPE_CODE_TYPEDEF:
        if kind.name in UNITS.values():
            return Text(kind.name)
        if kind.name == "bigint":
            return BigInteger(value)
        kind = kind.target()
    return None


class Printers(gdb.printing.PrettyPrinter):
    """Chooses the printer of a value."""

    def __init__(self):
        super().__init__("rt")

    def __call__(self, value):
        kind = value.type.strip_typedefs()
        if kind.code == gdb.TYPE_CODE_PTR:
            return of_pointer(value)
        if kind.code == gdb.TYPE_CODE_STRUCT:
            return of_structure(value, kind)
        return of_named(value)


class Real(gdb.Function):
    """$rt(value): an object of any type as one of the type that it has, whose fields `p $rt(user).name` reads."""

    def __init__(self):
        super().__init__("rt")

    def invoke(self, value):
        found = real(value) if is_any_object(value.type) else None
        return value if found is None else found


Real()
gdb.printing.register_pretty_printer(gdb.current_objfile(), Printers(), replace=True)
