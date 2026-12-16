# Security policy

Flight is a developer preview. Use trusted test pages and synthetic data only. Do not use it for banking, confidential browsing, credentials or production account sessions.

## Boundaries

- Network requests may follow redirects and load subresources. Navigation cookies are in memory. Browser-grade isolation, origin policy enforcement and content sandboxing are incomplete.
- Live tabs run remote JavaScript in a separate process with the user's OS privileges. Process separation alone cannot contain a compromised engine.
- The desktop uses an environment allowlist. On Windows, Flight assigns a renderer to a [job object](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) before allowing the engine to start. Closing the job cleans up its processes. This does not limit their filesystem or network privileges.
- Live forms can send data to websites. Use synthetic values only. The static reader has limited GET support and an optional loopback Boa worker enabled with **--local-scripts**.
- Live checks contact public websites. Review local reports for URLs, console messages and page content before sharing them.
- AI providers receive submitted drafts. Review the endpoint, model, URL suggestions and page text. Keep API keys out of prompts, tickets and screenshots.

## Private reporting

Use the repository Security tab's private reporting feature if available. Otherwise request a private contact channel in a public issue without disclosing technical details. Share the affected revision, platform, impact and a minimal safe reproduction privately.
