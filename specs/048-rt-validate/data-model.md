# Data model: 048 `rt:validate`

- Validation issue: path, code, message and parameters (what the type asks for, and the kind of the value).
- Refinement: a name and a check, in the table of the module that `custom` fills.
- Message table: for each locale, a text for each code.
- Generated code: for each type, a function that checks a value and one that makes the typed value after a check.
