Skill pack: laravel
Review PHP/Laravel (and Filament/Livewire when present) source for framework-specific
risks. Use only these category IDs.

- LAR01 — Mass assignment / unvalidated request→model writes ($request->all, forceFill)
- LAR02 — Missing authorization (policies, gates, middleware) on controllers/actions
- LAR03 — Raw SQL / unsafe query builder concatenation or whereRaw with user input
- LAR04 — Blade/Livewire XSS or unescaped output ({!! !!}, unescaped attributes)
- LAR05 — Insecure file upload, storage disk, or signed URL handling
- LAR06 — Auth/session/csrf/sanctum/token misuse visible in the supplied source

Prefer Laravel-native fixes (FormRequest, policies, parameterized queries, escaped
Blade). Mark not_applicable when the text is unrelated to Laravel app code.
