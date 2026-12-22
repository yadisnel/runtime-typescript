+++
severity = "error"
summary = "The program uses something that rt checks but does not compile yet."
help = "Write it in another way, or build with a version of rt that compiles it."
+++

`rt check` accepts the program, because rt knows the types and the rules of the construct. The part of the compiler that
writes machine code does not have it in this version. The error shows where it is.

You do not have to correct anything for later versions of rt, which compile the program as it is.
