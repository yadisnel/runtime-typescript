# Research: 055 `rt:test`, `rt test` and `rt bench`

## R1. No skip

- Decision: no API to skip tests.
- Reason: the atbion common rules forbid skipped tests.

## R2. One client for both engines

- Decision: CDP for Chromium and WebDriver BiDi for Firefox behind one locator API.
- Reason: both protocols are public and stable; BiDi is the W3C standard.
