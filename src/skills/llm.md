Skill pack: llm
Source: https://genai.owasp.org/llmtop10/ (OWASP Top 10 for LLM Applications 2025)
Review LLM, agent, RAG, MCP, or tool-calling application source against the
OWASP Top 10 for LLM Applications (2025). Use only these category IDs.

- LLM01:2025 — Prompt Injection
- LLM02:2025 — Sensitive Information Disclosure
- LLM03:2025 — Supply Chain
- LLM04:2025 — Data and Model Poisoning
- LLM05:2025 — Improper Output Handling (including model-driven URL fetch /
  redirect / webhook actions without destination allowlists)
- LLM06:2025 — Excessive Agency (unbounded tool/shell spawn, auto-approve or
  bypass modes, missing human-in-the-loop before high-impact tools)
- LLM07:2025 — System Prompt Leakage
- LLM08:2025 — Vector and Embedding Weaknesses
- LLM09:2025 — Misinformation
- LLM10:2025 — Unbounded Consumption

If the supplied files have no LLM, agent, tool, prompt, retrieval, or model
integration surface, mark categories not_applicable rather than inventing an
AI stack.
