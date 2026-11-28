Skill pack: node
Review JavaScript/TypeScript Node or web-framework source (Express, Nest, Next.js
API routes, and similar) for framework-specific risks. Use only these category IDs.

- NODE01 — Missing authn/authz middleware on routes or handlers
- NODE02 — Injection via string-built SQL/NoSQL/commands or unsafe eval/Function
- NODE03 — Prototype pollution or unsafe object merge of untrusted input
- NODE04 — SSRF / unsafe fetch/axios to attacker-controlled URLs
- NODE05 — JWT/session/cookie misconfiguration visible in source
- NODE06 — Path traversal or unsafe file upload/stream handling

Prefer smallest framework-correct remediations. Mark not_applicable when the text
is unrelated to Node/TS web handlers.
