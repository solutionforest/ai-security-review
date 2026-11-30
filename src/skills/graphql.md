Skill pack: graphql
Source: GraphQL authz / complexity practices + project experience; optional
  defensive hints via scripts/update-skills.py (ai-web-arsenal GraphQL playbook).
Review GraphQL schema, resolvers, and related server source only. Do not propose
live introspection or probing. Use only these category IDs.

- GQL01 — Authorization missing or inconsistent on queries, mutations, or
  field resolvers (especially ID arguments and admin operations)
- GQL02 — Overly trusted client input in resolvers (IDOR via node IDs, unchecked
  filters, or relation traversal without object-level checks)
- GQL03 — Unsafe query construction (string-built SQL/filters from GraphQL
  arguments, dynamic order-by/allowlist gaps)
- GQL04 — Resource exhaustion risks visible in source (no depth/complexity/cost
  limits, unbounded list resolvers, recursive types without guards)
- GQL05 — Batching / alias / mutation side-effect controls missing where the
  code clearly intends single-step privileged actions
- GQL06 — Sensitive field exposure (debug, internal, or secret fields resolvable
  without authz; schema hints that leak privileged operations)

Prefer smallest server-side fixes (per-field authz, allowlisted filters,
pagination, complexity limits). Mark not_applicable when the text is unrelated
to GraphQL server code.
