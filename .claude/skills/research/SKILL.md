---
name: research
description: Use before recommending a stack, library, tool or practice, before adopting an open-source project, or when asked whether something works for learning (timers, repetition, feedback). Researches the current state on the web, checks open-source quality with real data, and for learning effects reads scientific papers and judges how well they fit our case.
---

# Research before recommending

The owner wants advice grounded in the current state of the world, not in model
memory. Pick the part that matches the question.

## A. Stack, library, tool or practice

1. Search the web for how it is done **now** (current year): popular, maintained,
   recommended. Several queries in one turn; prefer primary sources (official
   docs, release notes) over SEO blogs.
2. Recommend one option, give the trade-offs that matter for this project
   (Rust + React, the teacher's PC as the server, one school), cite sources.

## B. Adopting open source

Check quality with real data before recommending it:

- `gh api repos/<owner>/<repo>`: stars, open issues, last push, licence, archived.
- `gh api repos/<owner>/<repo>/contributors`: share of the top contributor
  (bus factor), how many people have 10+ commits.
- Releases: recent and regular? Breaking changes in minor versions?
- Usage: crates.io (`https://crates.io/api/v1/crates/<name>`, recent downloads)
  or npm (`https://api.npmjs.org/downloads/point/last-week/<name>`).
- Licence: permissive only (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode). No AGPL,
  GPL or LGPL in what we link: the code is all rights reserved and the exe
  goes to the school's PCs.

Verdict per project: take it, take it with a named risk, or build it ourselves.

## C. Does it work for learning?

1. Search for meta-analyses first, then randomised experiments, then the rest.
2. Report each source with numbers: design, sample size, population, effect size
   or the key result.
3. Separately, give an honest verdict per source: does it transfer to our case
   (language learners, our task, our ages) or is applying it a stretch (lab task,
   tiny sample, no control group, other domain, vendor-funded)?
4. Say plainly when no study answers the exact question, and say what our own
   data could measure instead.

Always end with a "Sources:" list of the URLs used.
