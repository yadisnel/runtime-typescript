# Specification 050: `rt:mail`

**Branch**: `050-rt-mail` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: the `rt:mail` row of section 12.1 (SMTP sending and JSX email templates); decision D-027.

## Summary

`rt:mail` sends email over SMTP with TLS, authentication, connection pooling and DKIM signing, and renders email
templates written in JSX with layout components that produce the table-based HTML mail clients display, with CSS inlined
and a text version derived from the HTML. A queue built on server tasks sends with retries outside the request, and an
in-memory mailer collects messages in tests.

## User stories

### Story 1: transactional email (P1)

As a developer, I want to send a welcome email from a JSX template after sign-up, without blocking the request.

Independent test: a test SMTP server (Mailpit in Docker) receives the message with HTML, text and a DKIM signature that verifies.

Acceptance scenarios:

1. Given `mail.queue(mailer).enqueue(message)` in an action, when the action returns, then the message is sent by a task and received by the SMTP server.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-mail.md` exists with its behaviour.
- **FR-002**: The SMTP client requires STARTTLS or implicit TLS unless `secure: "none"` is set explicitly, authenticates with PLAIN, LOGIN or XOAUTH2, and pipelines commands.
- **FR-003**: Messages are valid MIME (RFC 5322, RFC 2045 to 2049) with UTF-8 headers, alternatives, attachments and inline images; DKIM signatures verify.
- **FR-004**: `mail.render` renders JSX with the server renderer of 042, inlines CSS and derives text.
- **FR-005**: The queue retries 4xx answers with backoff and drops 5xx answers with an error log; it never loses a message during shutdown when the backend is shared (044 FR-010).
- **FR-006**: `mail.test` records messages for assertions.

### Success criteria

- **SC-001**: Every symbol has tests against Mailpit.
- **SC-002**: Rendered templates display correctly in the HTML snapshots of the email layout suite (tables, inline styles, no external CSS).
- **SC-003**: Sending 1,000 messages through a pool of 4 connections per core completes under 5 s against a local server.

## Edge cases

- A recipient refused by the server: reported in `rejected`, the others sent.
- An SMTP server without STARTTLS and `secure` unset: `ERR_SMTP_TLS_REQUIRED`.
