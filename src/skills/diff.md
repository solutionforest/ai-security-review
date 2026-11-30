Skill pack: diff
Source: project-local change-focused checklist (no external standard ID set).
Review the supplied source as a change-focused differential security pass.
Assume the files may be new or recently changed. Use only these category IDs.

- DIFF01 — New or changed paths missing authorization checks
- DIFF02 — New trust-boundary crossings (user input, files, network, jobs)
- DIFF03 — Removed, skipped, or weakened existing security controls
- DIFF04 — New injection, deserialization, template, or query surfaces
- DIFF05 — New secret, config, or PII exposure introduced by the change

Prefer evidence grounded in the supplied text. If a control appears elsewhere
outside the supplied files, use needs_validation and state that missing fact.
