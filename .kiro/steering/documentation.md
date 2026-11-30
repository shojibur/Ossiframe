---
inclusion: fileMatch
fileMatchPattern: ["docs/**", "README.md", "CONTRIBUTING.md", "SECURITY.md", "CHANGELOG.md", "templates/starter/README.md"]
---
# Documentation

## Ownership
One owning document per topic (`docs/README.md` lists them). Link to the owner instead of repeating it. Verification records in `docs/verification/` hold evidence only.

## Claims
- Status words: **Implemented**, **Verified live** (date, server class, link to the record), **Partly verified** (link), **Not verified**. Never call something verified without a record.
- Never write server IP addresses, real host names, secrets or local home paths. Use 203.0.113.x, 198.51.100.x and example.com.
- No mock screenshots in public docs. Screenshots come from release builds against real servers.

## Style
Plain, concise English, one idea per sentence, no marketing language. Public docs never depend on `.kiro/` files and do not cite spec task numbers; existing verification records keep their historical task references.

## Site
- `docs/` is also the VitePress site (`docs/.vitepress/`). Topic pages include guide sections through `<!-- #region name -->` markers; move a marker with its heading.
- `pnpm docs:build` fails on dead internal links. The documentation hook runs it after edits; after a successful build it skips edits within the next 2 minutes.
