# Research: 015 Compile-time evaluation

## R1. Child process with Landlock and seccomp

- Decision: D-020.
- Reason: confinement by the kernel holds even against a defect in the compiler; Landlock needs no privileges.
- Alternatives: an in-process interpreter (contradicts principle III); namespaces (need privileges in some
  containers).
