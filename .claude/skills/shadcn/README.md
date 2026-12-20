# shadcn skill (third-party)

The official shadcn/ui skill: how to add, compose and style shadcn
components. Claude loads it by itself when it works on `web/` (it has a
`components.json`).

- Source: `skills/shadcn/` of <https://github.com/shadcn-ui/ui>, commit
  `1ce6afd323885eb1844bf4812f1555ca9dba01fc` (2026-12-07), the newest change
  to that folder on 2026-12-20.
- Licence: MIT, copyright shadcn; the notice is in `LICENSE.md`.
- Kept verbatim except two lines of `SKILL.md`: `allowed-tools` and the
  project-context command at load run the CLI pinned in `web/package.json`
  (`pnpm --dir web exec shadcn ...`) instead of `npx shadcn@latest`, which
  would download an unpinned version, pre-approved, from the repository
  root (where it finds no `components.json`). An update is a copy of the
  folder from a newer commit plus these two lines again. The only lint
  exceptions for it are in `.agnix.toml` (body over 5,000 tokens) and
  `.rumdl.toml` (upstream's Markdown style).
- `assets/showcase/` and `scripts/` are upstream's helpers for a design
  system page; `evals/` and `agents/` serve other tools.

Things to know when using it here:

- Its examples use `npx shadcn@latest`. Run the project's pinned CLI
  instead: `pnpm --dir web exec shadcn ...`.
- Its "design system from a DESIGN.md" flow scaffolds a new app. Our
  `docs/DESIGN.md` is the rule book for the existing app, not that input.
