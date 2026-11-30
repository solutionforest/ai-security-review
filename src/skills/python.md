Skill pack: python
Source: Django / Flask / FastAPI-style Python web security practices + project
  experience (hand-maintained checklist).
Review Python web application source (Django, Flask, FastAPI, and similar) for
framework-specific risks. Use only these category IDs.

- PY01 — Missing authentication/authorization on views, dependencies, or
  admin/staff actions
- PY02 — SQL injection via raw SQL / string-built queries / unsafe extra()
- PY03 — SSTI or unsafe template rendering of untrusted input
- PY04 — Insecure deserialization (pickle, yaml.load, marshal) of untrusted data
- PY05 — SSRF or unsafe requests to attacker-controlled URLs
- PY06 — Path traversal / unsafe file upload handling
- PY07 — Mass assignment / unchecked model form or schema dumps into privileged
  fields (Django ModelForm exclude gaps, Pydantic/ORM dumps with extra fields)
- PY08 — CSRF / session cookie misconfiguration visible in source for
  cookie-authenticated mutating endpoints

Source checklist (static only):
- Django: login_required/permission_required/user_passes_test or DRF permissions
  should appear on privileged views; raw()/extra() need parameterization.
- Flask: before_request / decorators should gate mutating routes; Jinja autoescape
  must not be disabled around user data.
- FastAPI: Depends() auth and response models should not blindly reflect secrets;
  Query/Path IDs need ownership checks in the path operation.
- Uploads: content-type and path join must not trust client filenames alone.

Prefer framework-native validation and ORM parameterization. Mark not_applicable
when the text is unrelated to Python web handlers.
