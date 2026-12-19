# Security policy

## Supported versions

Only the [latest release](https://github.com/Pokeralho/kalkan-rs/releases/latest) receives fixes.

## Reporting a vulnerability

Please do **not** describe a vulnerability in a public issue. Use GitHub's private reporting:
[Security → Report a vulnerability](https://github.com/Pokeralho/kalkan-rs/security/advisories/new).
If that page is not available, open an issue that only asks for a private contact, without details.

Useful to include: Kalkan-RS version, Windows or Linux version, what an attacker can do and under which conditions
(a malicious theme, a malicious media file, another local user...), and steps or a proof of concept.

## Scope

Kalkan-RS runs as your user, starts with the system when `autostart` is on, loads themes, GIFs and videos from disk,
reads hardware telemetry and talks to the cooler's display over a serial port. Problems in any of these are in scope,
including a theme or media file that makes the service run code, read files it should not, or crash in a loop.
