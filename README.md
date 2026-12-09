# Outreach (personal Splee)

A trimmed, single-user fork of [Splee](https://github.com/Iweisc/splee) (AGPL-3.0, see LICENSE) for Dan's own lead
generation: project research → campaigns → leads (CSV / own lists) → personalised emails from his own mailbox →
inbox and replies, plus manually sent LinkedIn messages.

- No sign-in: every request runs as the owner. Backend and dashboard listen on 127.0.0.1 only — never expose them.
- AI runs through the local `claude` CLI (Sonnet only, see `backend/.env`).
- Run guide (paths, start/stop, traps): `D:\Project_Outreach\FUTTATAS.md`.

Removed from upstream: landing page, sign-up/sign-in/2FA/SSO/passkeys, teams, API/MCP/webhooks, CRM and deals,
calls/SMS/dialers, meetings/booking, payments, social posting, Slack/Sheets/no-code integrations, browser extension,
domain purchase, visitor tracking, and the background LLM workers that served those features.
