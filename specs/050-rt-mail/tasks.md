# Tasks: 050 `rt:mail`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/mail/tests/`: Mailpit fixture and DKIM verification; fail first (FR-002, FR-003)

## Phase 2: the module
- [ ] T002 [US1] `std/mail/` and `crates/rt-std-mail`: `mail.smtp`, `Mailer.prototype.send`, `Mailer.prototype.verify`, `Mailer.prototype.close`, `mail.render`, `mail.Email`, `mail.Section`, `mail.Button`, `mail.Preview`, `mail.queue`, `MailQueue.prototype.enqueue`, `mail.test`, `MailMessage` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006)
- [x] T003 MIME builder in `crates/rt-std-mail/src/mime.rs` (FR-003)
- [ ] T004 `std/mail/render.ts`: CSS inlining and text derivation (FR-004)
- [ ] T005 `std/mail/queue.ts`: queue on server tasks (FR-005)

The Rust part of T002 is in `crates/rt-std-mail`: `address.rs`, `mime.rs`, `dkim.rs` and `smtp.rs`, a client without
sockets that gives the bytes to write and says when TLS starts. T002 still needs `std/mail/` with its pool of connections,
and T001 a run against Mailpit.

## Phase 3: closing
- [ ] T006 `docs/tracking.md`: throughput measurement and HTML snapshots (SC-002, SC-003)
- [ ] T007 `docs/tracking.md`: coverage at 95 % (SC-001)
