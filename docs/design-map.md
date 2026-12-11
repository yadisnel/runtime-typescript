# Design document map

The source of every specification is the design document "rt. A TypeScript runtime compiled to native code for
high-performance web applications", version 0.1 of 7-12-2026, by Yadisnel Galvez, written in Spanish and kept outside
the repository. This table maps each of its sections to the specifications that turn it into requirements, and to the
decisions that changed or completed it.

| Section of the design document | Specifications | Decisions |
| --- | --- | --- |
| 1. Summary, figure 1 (layers) | 001, 002, 003, 021, 042 | D-002, D-005 |
| 2.1 Goals | 057 (performance), 016 (diagnostics), 056 (security), 041 (development experience) | |
| 2.2 Non-goals (no npm, no Node APIs, no eval, no React, no JIT) | 003, 059 | |
| 3.1 Accepted and rejected constructs | 003, 007, 008, 009 | D-010 |
| 3.2 Numbers | 004, 022 | D-016 |
| 3.3 Strings | 004, 010, 025 | D-018 |
| 3.4 Errors | 005, 029 | D-011 |
| 3.5 Compile-time evaluation | 015 | D-020 |
| 4.1 Compiler phases, figure 2 | 006, 007, 008, 009, 012, 052, 043, 013 | D-028, D-046, D-052 |
| 4.2 Incremental compilation and cache | 018 | |
| 4.3 Diagnostics | 016, 064 | |
| 4.4 Debugging | 017 | D-024 |
| 5 Runtime, figure 3; 5.1 one core, one world | 002, 054 | D-005, D-021, D-036 |
| 5.2 Memory | 011 | D-019 |
| 5.3 Concurrency inside a core | 002, 009 | |
| 5.4 Communication between cores | 030 | |
| 5.5 Blocking work | 002, 060 | |
| 5.6 I/O and TLS | 002, 032 | D-004, D-049 |
| 6.1 The CLI | 040 and the specification of each command | D-001 |
| 6.2 Project structure | 040 | |
| 6.3 The first handler | 014, 021, 033 | D-017 |
| 6.4 File-based routes | 033 | |
| 6.5 Middleware and context | 033 | |
| 6.6 Daily development | 041 | D-022 |
| 7.1 Build | 013, 052 | D-009 |
| 7.2 Deployment | 054, 039 | |
| 7.3 Startup | 054 | D-037 |
| 7.4 Serving: the life of a request, figure 5 | 002, 011, 033 | |
| 7.5 Shutdown and update | 054 | D-022 |
| 7.6 Errors in production | 005, 054 | D-035 |
| 8 SSR and UI framework; 8.1 to 8.3 | 042 | |
| 8.4 Islands and hydration | 043 | D-028 |
| 8.5 Static pages | 043 | D-012 |
| 9 Server functions, figure 8 | 044 | D-013 |
| 9.4 Streams and several cores | 030, 035, 037, 044 | D-027 |
| 10 Assets, figure 9 | 045 | D-012, D-029 |
| 10.3 Files uploaded by users | 051 | D-027 |
| 11 Dependencies in strict mode, figure 10 | 059, 060, 061 | D-014 |
| 12 Standard library, figure 11; 12.1 module catalogue | 019, 021 to 039, 046 to 051 | D-011 |
| 12.2 Design rules | 019 to 051 (each module) | |
| 13.1 Observability | 038, 053 | D-037 |
| 13.2 Tests | 055, 020 | D-023 |
| 13.3 Secure by default | 056 | D-035 |
| 14 Performance targets | 057 | |
| 15.1 Risks | 007, 011, 020, 057 | D-019 |
| 15.2 Open questions | D-001, D-010, D-011, D-012, D-013, D-014 | |
| 16 Roadmap (M0 to M5) | `README.md`, order of the specifications | |
| Appendix A Glossary | `docs/glossary.md` | |
