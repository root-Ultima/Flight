# Security policy

Flight is a developer preview. Use trusted test pages and synthetic data only. Do not use it for banking, confidential browsing, credentials or production account sessions.

## Boundaries

- Network requests may follow redirects and load subresources. Navigation cookies are in memory. Browser-grade isolation, origin policy enforcement and content sandboxing are incomplete.
- Public page JavaScript is disabled. The optional **--local-scripts** flag enables a small inline-script bridge only on numeric loopback addresses. Use it only with local fixtures you control. The worker has a timeout, no provided host bindings and a cleared environment, but no OS-level sandbox.
- GET fields are included in the resulting URL and history. Never enter secrets. Password fields and POST forms are excluded.
- AI providers receive submitted drafts. Review the endpoint, model, URL suggestions and page text. Keep API keys out of prompts, tickets and screenshots.

## Private reporting

Use the repository Security tab's private reporting feature if available. Otherwise request a private contact channel in a public issue without disclosing technical details. Share the affected revision, platform, impact and a minimal safe reproduction privately.
