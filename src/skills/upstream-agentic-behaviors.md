# Upstream: agentic attack detections (runtime)

Human-facing provenance notes for skill authors. **Not injected into model
prompts.**

## Complementary layer

[ThreatDefence/agentic-attack-detections](https://github.com/ThreatDefence/agentic-attack-detections/)
is an MIT-licensed **runtime detection** project: Sigma, KQL, Suricata, Zeek,
YARA, STIX/IOCs for agentic *attack frameworks* and AI-agent behaviors observed
in logs and network traffic.

`ai-security-review` stays **source-only**. Do **not** import their rules,
IOCs, Suricata signatures, framework user-agents, or offensive tool inventories
into this CLI, skill packs, or Docker image.

| When | Use |
| --- | --- |
| PR / CI on committed source | This repo (`llm` / `aisvs` skill packs) |
| SIEM / IDS / hunting after deploy | ThreatDefence detections |

## Defensive themes adapted into AISVS / LLM

Distilled from their public `behaviors/` hunts (concept only):

1. **Agent → shell / attack-tool spawn** → `AISVS-AGENT`, `LLM06:2025`
2. **Unbounded MCP / broad tool servers** → `AISVS-MCP`
3. **Model-driven URL fetch / OOB callback risk** → `AISVS-OUTPUT` / `LLM05:2025`
4. **Server-side model API clients + secrets** → `AISVS-ACCESS`
5. **Auto-approve / bypass modes** → `AISVS-AGENT`, `LLM06:2025`

Prompt wording must stay advisory and evidence-bound: missing allowlists, HITL,
or tool-result validation — never how to run scanners or reproduce attacks.

## Refresh policy

When ThreatDefence publishes new *behavior* themes that map to source-visible
controls, update `aisvs.md` / `llm.md` and this file in the same PR. Do not
vend their generated rule packs.
