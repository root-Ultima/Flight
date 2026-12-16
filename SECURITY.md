# Security

Flight is an experimental, single-process browser. Use only trusted test pages. Do not use it for accounts, private browsing, payments or sensitive documents.

Pages can make additional network requests for stylesheets, images and fonts. The application does not enforce a production browser security model. Resource limits do not protect against all memory exhaustion or malicious inputs.

The optional AI panel posts a user-reviewed draft to the configured local Ollama service on loopback. Treat page text and model output as untrusted. The model service determines whether requests leave the device.

## Reporting a vulnerability

Use the private reporting option on the repository Security tab if available. If unavailable, request a private contact channel in a public issue without including technical details. Never post credentials, personal information or a working exploit in an issue. Include the affected commit, platform, impact and a minimal safe reproduction in the private report.
