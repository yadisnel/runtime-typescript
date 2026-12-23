# Data model: 025 `rt:text`

`Regex`: pattern, flags, the place of the groups of each name. The compiled program is of the runtime, which looks for
it by pattern and flags. The tables of a template of `re` are in the read-only memory of the program. Each core keeps
the last 128 patterns that were compiled while the program runs.

`RegexMatch`: text, index in UTF-16 units, groups.
