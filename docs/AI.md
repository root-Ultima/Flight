# AI provider setup

| Provider | Configuration |
| --- | --- |
| Ollama | Run a local model and enter its exact name. Flight calls the generate endpoint on 127.0.0.1 port 11434. |
| OpenAI | Supply a personal API key and a model available to that account. Flight uses the [Responses API](https://developers.openai.com/api/docs/quickstart) with storage disabled. |
| OpenRouter | Supply an API key or use the [PKCE sign-in flow](https://openrouter.ai/docs/guides/overview/auth/oauth). Open the copied URL in a trusted browser within three minutes. The callback uses a random local port. |
| Chat Completions | Enter the complete endpoint URL and a model ID. HTTPS is required outside loopback. The endpoint must accept a compatible non-streaming chat request. |

The sign-in flow obtains an API key from OpenRouter. It does not use a ChatGPT subscription. Never share the authorization URL or paste secrets into a page. Keys stay in process memory and are cleared from panel state on provider change or **Clear session**. Clearing the panel cannot recall a request already sent.

**Preview page text in draft** copies up to 6,000 characters. Inspect the draft before sending. Model-generated text is untrusted. In suggestion mode a single HTTPS URL can be opened only after the user approves it. Arbitrary commands, autonomous desktop control and automatic form submission are outside this build.

Unit tests cover response parsing and transport restrictions. Real provider billing, OAuth and model behavior require separate live checks with an authorized account.
