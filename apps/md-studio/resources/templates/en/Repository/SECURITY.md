<!-- lumi:
  name: SECURITY.md
  summary: How to report vulnerabilities, supported versions, response times
  keywords: security vulnerability report cve policy
  saveAs: SECURITY.md
  order: 40
-->
# Security Policy

## Supported versions

*List only the versions that get fixes. Anything not listed will not be fixed.*

| Version | Security fixes |
| ----- | :-------: |
| 1.x   | ✓ |
| 0.9.x | ✓ |
| ≤ 0.8 | ✗ |

## Reporting a vulnerability

> [!IMPORTANT]
> **Please do not open a public issue.** If it becomes known before it is fixed, users are put at risk.

- Email: {{cursor}}
- Or use **Security ▸ Report a vulnerability** in the GitHub repository.

It helps us fix it much faster if you include:

- What kind of vulnerability it is
- **Steps to reproduce**
- Affected versions
- How far it goes (read · write · execute)
- Proof-of-concept code, if you have it

## What we do

| When | What |
| ---- | ---- |
| Within 2 business days | We acknowledge your report |
| Within 7 business days | We tell you whether we reproduced it and how severe it is |
| Within 90 days | We release a fix |

If a fix takes longer, we will keep you informed.

## Disclosure

We announce it after releasing the fixed version. If you wish, **we credit you by name in the
advisory** — or keep you anonymous if you prefer.

## Out of scope

*Stating up front what we don't treat as a security issue saves everyone time.*

- Problems that occur only in outdated versions
- Problems that occur only when the user deliberately configures something unusual
- Reports consisting only of automated scanner output (please describe the real impact)
