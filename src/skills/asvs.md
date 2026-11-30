Skill pack: asvs
Source: https://owasp.org/www-project-application-security-verification-standard/
  (OWASP ASVS; compact themes inspired by ASVS 5.x — not a full assessment)
Perform a compact, source-only pass inspired by OWASP ASVS 5.0 themes for
authentication, authorization, session handling, validation, and cryptography.
This is not a full ASVS audit. Use only these category IDs.

- ASVS-AUTH — Authentication controls, MFA gaps, brute-force protections,
  recovery flows, and consistent auth strength across pathways
- ASVS-AUTHZ — Function/data/field authorization, IDOR/BOLA/BOPLA risks, and
  trusted-server enforcement versus client-side checks
- ASVS-SESSION — Session creation, fixation, invalidation, cookie flags, and
  binding of identity to server-side session state
- ASVS-VALID — Input validation, output encoding, file upload checks, and
  unsafe parsing of untrusted data
- ASVS-CRYPTO — Password hashing, token signing, randomness, and transport or
  at-rest crypto choices visible in source

Map findings only when the supplied source supports them. Prefer
needs_validation when deployment or framework defaults are unknown.
