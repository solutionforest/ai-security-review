Skill pack: laravel
Source: Laravel / Filament / Livewire security practices + project experience;
  optional defensive hints via scripts/update-skills.py (ai-web-arsenal playbooks).
Review PHP/Laravel (and Filament/Livewire when present) source for framework-specific
risks. Use only these category IDs.

- LAR01 — Mass assignment / unvalidated request→model writes ($request->all,
  forceFill, unguarded create/update, unchecked relation sync)
- LAR02 — Missing authorization (policies, gates, middleware, Filament resource
  can* methods) on controllers, Livewire actions, or admin resources
- LAR03 — Raw SQL / unsafe query builder concatenation or whereRaw/orderByRaw/
  selectRaw with user input
- LAR04 — Blade/Livewire XSS or unescaped output ({!! !!}, unescaped attributes,
  wire:model into unsafe HTML contexts)
- LAR05 — Insecure file upload, storage disk, or signed URL handling
- LAR06 — Auth/session/csrf/sanctum/token misuse visible in the supplied source
- LAR07 — Tenant / school / org scoping gaps on queries that load another
  principal's records by client-supplied IDs
- LAR08 — Queue/job/command privilege gaps (jobs that trust serialized actor
  state, or artisan paths that mutate privileged data without authz checks)

Source checklist (static only):
- Controllers/Livewire: every mutating action should show authorize(), a policy,
  middleware, or an equivalent gate before writes.
- Eloquent: prefer FormRequest validated()/safe() over all()/input() into fill.
- Filament: look for missing canView/canEdit/canDelete or resource-level policy.
- Routes: api/web groups should not expose privileged actions without middleware.
- Jobs: check handle() does not assume the queued payload's actor is still valid.

Prefer Laravel-native fixes (FormRequest, policies, parameterized queries, escaped
Blade). Mark not_applicable when the text is unrelated to Laravel app code.
