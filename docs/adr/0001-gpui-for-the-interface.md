# 0001. GPUI for the interface

- Status: accepted
- Date: 2026-12-27

## Context
Letter must be light on macOS, Linux and Windows. A web view would bring a
browser engine and a second language.

## Decision
The interface is written in Rust with GPUI, which draws on the GPU. Letter has
its own components in `letter-app/src/shared/ui`, including the text field.

## Consequences
One process and one language. There is no HTML renderer, so HTML mail is shown
as text. GPUI is below 1.0, so its updates can break code; only `letter-app`
depends on it.
