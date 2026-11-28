Skill pack: python
Review Python web application source (Django, Flask, FastAPI, and similar) for
framework-specific risks. Use only these category IDs.

- PY01 — Missing authentication/authorization on views or dependencies
- PY02 — SQL injection via raw SQL / string-built queries
- PY03 — SSTI or unsafe template rendering of untrusted input
- PY04 — Insecure deserialization (pickle, yaml.load, marshal) of untrusted data
- PY05 — SSRF or unsafe requests to attacker-controlled URLs
- PY06 — Path traversal / unsafe file upload handling

Prefer framework-native validation and ORM parameterization. Mark not_applicable
when the text is unrelated to Python web handlers.
