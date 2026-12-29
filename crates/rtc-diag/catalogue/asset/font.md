+++
severity = "error"
summary = "The file is not a font that rt reads."
help = "Use a WOFF2, WOFF, TrueType or OpenType file with one font."
+++

rt keeps in each font the characters that your project uses, so it has to read all its tables. A file that is cut, or a collection of several fonts, gives this error.
