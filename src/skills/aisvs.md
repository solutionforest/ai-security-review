Skill pack: aisvs
Source: https://github.com/OWASP/AISVS (OWASP AISVS stable 1.01; chapters
  C02/C05–C10 as compact themes — not a full assessment)
Perform a compact, source-only pass inspired by OWASP AISVS 1.01 (Artificial
Intelligence Security Verification Standard). This is not a full AISVS audit and
does not cover training-data pipelines, MLOps lifecycle, or infra ops that are
invisible in application source. Prefer `needs_validation` / `not_applicable`
for those. Use only these category IDs.

Cite findings as advisory mappings (for example `v1.01-C2.*` themes), not as a
certified AISVS assessment.

- AISVS-INPUT — Prompt / user-input validation and prompt-injection defenses
  visible in application code (AISVS C02 themes)
- AISVS-ACCESS — Authn/authz for AI endpoints, model/tool credentials, and
  tenant isolation around AI features (C05). Also note when server-side model
  API clients load secrets from env/config with no visible egress or audience
  restriction in the supplied source (use `needs_validation` for undeclared
  network policy).
- AISVS-OUTPUT — Model output handling: encoding, policy checks before acting on
  model text, unsafe eval/exec of model content (C07). When model output drives
  URL fetch / redirect / webhook calls, check for missing allowlists that would
  block out-of-band callback hosts (report missing control only; do not invent
  payloads).
- AISVS-RAG — Memory, embeddings, vector DB, and retrieval path controls:
  filter/ACL before retrieve, sensitive chunk handling (C08)
- AISVS-AGENT — Orchestration and agentic tool use (C09): deny-by-default tool
  allowlists; human-in-the-loop before shell/exec or destructive tools; no
  production auto-approve / bypass flags that skip approval; bounded agency;
  untrusted tool-result handling before feeding results back into the model or
  mutating state. Flag agent code that shells out or invokes broad OS/network
  tools without an allowlist or approval gate when that path is visible in source.
- AISVS-MCP — Model Context Protocol client/server wiring (C10): tool exposure
  surface, transport trust, credential scope. Reject wiring that exposes a full
  OS shell or unbounded “pentest toolkit” MCP server to application agents
  without allowlists, authn, and least-privilege credentials. Prefer
  `needs_validation` when transport auth is configured outside the supplied
  files.
- AISVS-SUPPLY — Model/artifact integrity checks, pinned model IDs, and
  unverified remote model loads visible in source (C06 themes only)

If the supplied files have no LLM, agent, RAG, MCP, prompt, embedding, or model
client surface, mark categories `not_applicable` rather than inventing an AI
stack. Do not invent exploit steps; report only what the source supports.
