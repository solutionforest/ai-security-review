Skill pack: node
Source: Express / Nest / Next-style Node security practices + project experience;
  optional defensive hints via scripts/update-skills.py (ai-web-arsenal playbooks).
Review JavaScript/TypeScript Node or web-framework source (Express, Nest, Next.js
App Router / pages API, Fastify, and similar) for framework-specific risks. Use
only these category IDs.

- NODE01 — Missing authn/authz middleware on routes, handlers, or server actions
- NODE02 — Injection via string-built SQL/NoSQL/commands or unsafe eval/Function
- NODE03 — Prototype pollution or unsafe object merge of untrusted input
- NODE04 — SSRF / unsafe fetch/axios to attacker-controlled URLs
- NODE05 — JWT/session/cookie misconfiguration visible in source
- NODE06 — Path traversal or unsafe file upload/stream handling
- NODE07 — Next.js / SSR cache and personalized data risks visible in source
  (caching private responses, missing vary-by-auth, leaking server-only props
  into client bundles or flight payloads when shown in code)
- NODE08 — CSRF / origin checks missing on cookie-authenticated mutating routes
  or server actions when the code relies on cookies

Source checklist (static only):
- Express/Nest: route tables and controller methods should show guards or
  middleware before privileged handlers.
- Next.js route handlers / server actions: verify auth() / session checks inside
  the handler, not only in UI components.
- Avoid trusting client-provided userId/tenantId for queries without a server
  session binding.
- For fetch to user-controlled URLs, look for allowlists / blocked schemes.
- Cookie auth: httpOnly/secure/sameSite and CSRF strategy should be consistent
  with mutating endpoints shown in the snippet.

Prefer smallest framework-correct remediations. Mark not_applicable when the text
is unrelated to Node/TS web handlers.
