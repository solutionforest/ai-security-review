Skill pack: secrets
Source: project checklist (common secret-handling failures; no single upstream
  ID set). Related reading: OWASP secrets / credential exposure guidance.
Look for credential and secret-handling issues visible in the supplied source.
Use only these category IDs.

- SEC01 — Hardcoded secrets, API keys, tokens, or passwords in source
- SEC02 — Secrets written to logs, responses, or client-visible output
- SEC03 — Default, example, or weak credentials committed as real config
- SEC04 — Private keys, keystores, or certificate material in source
- SEC05 — Sensitive values embedded in frontend, mobile, or otherwise public paths

Focus on concrete literals and obvious secret-handling sinks. Do not invent
secrets that are not evidenced by the text.
