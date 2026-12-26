# Security

## Reporting a vulnerability

Please do not report vulnerabilities in a public issue. Use the “Report a vulnerability” button in the “Security” tab on GitHub. Only the project's maintainers see the report.

Helpful details are your operating system, the Platini version, the steps to reproduce the problem and what an attacker gains from it. Do not send the real contents of `api-token`, `signing-key` or `platini.db`.

Only the latest version gets fixes.

## What Platini protects

| Area | Protection |
| --- | --- |
| Local API | Listens only on `127.0.0.1`. Every request needs a random 256-bit token in the `Authorization: Bearer` header. Only the WebSocket stream also accepts it in the address. |
| Websites in the browser | Requests with a foreign `Host` or `Origin` are rejected. There are no CORS permissions. |
| Overload | 64 KB per request, 100 requests per second, 5 per second on the webhook, 16 open streams. |
| Sets and watchers | Strict JSON schema with limits on length and count. Images and sounds are checked by their first bytes. Paths must be inside the allowed folder after resolving `..` and links. |
| Progress | HMAC-SHA256 per entry. The key is generated randomly for each installation and combined with a random value per profile. |
| Interface | Each window can only call the commands it needs. The Content Security Policy allows no foreign or inline scripts. |

On Linux and macOS, only your user can open the data folder (0700) and read `api-token` and `signing-key` (0600). On Windows, the access list of your user folder applies: you, administrators and the system.

## What Platini does not protect

- Programs running under your own user account can read the token, key and database and use them to unlock trophies.
- Backups are signed with a key from the source code so that other computers can read them. This detects damage and simple edits, not deliberate forgery.
- The platinum screenshot shows everything that is on the screen at that moment.
