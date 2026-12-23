# Parity page

A static site, published to GitHub Pages from main: which of this repository's cases match Roblox, one level per page. The first page
lists the categories, a category's page its groups, a group's page its cases, and a case with results has a page of them. r-engine,
r-object and r-interface each publish their own site; the tabs at the top of every page link to the other two.

Every case is in one of five states: Matches, Close, Differs, Not measured or Doesn't apply. [FORMAT.md](FORMAT.md) says what each means,
how they are counted, which reasons a case may give and what the data files hold. It is the same in all three repositories. This file
says how r-engine collects its cases.

## Files

- `collect.mjs`: this repository's part. It reads what CI's tests wrote and writes `parity.json` and the probes' results. The comment
  at its top says which tests, and what a case and a match are. A case with nothing to compare with takes its reason from the shared
  list in `states.mjs`; a reason that isn't there stops the build.
- `states.mjs`, `render.mjs`, `build.mjs`, `page.css`, `page.js`, `test.mjs`, `FORMAT.md`: the same files in all three repositories.
  `shared.json` names their contents, and `test.mjs` fails when one changes alone.

The workflow (`.github/workflows/ci.yml`) runs the tests with a records folder set, then `collect.mjs` and
`build.mjs`, and keeps the site as the `parity-page` artifact. On a push to main (a release's version bump included)
the `pages` job publishes it. That job checks out nothing and has only `pages: write` and `id-token: write`. A failed
publish does not fail the run: it leaves an error at the top of the run's page, and the live page stays as it was. The
repository variable `PARITY_PAGE=off` turns publishing off.

A push to main that changes this folder also starts `.github/workflows/parity-page.yml`, which rebuilds the site
from the `parity.json` and `results.json.gz` it already publishes and puts it live in a minute or two, without waiting
for the tests. When the published data has another format than the code reads, it leaves the page to CI. It can be run by hand too.

## Run it locally

```sh
node tools/parity-page/collect.mjs --records <dir> --out parity.json [--results results.json] --repo <owner>/<repo> --commit <sha>
node tools/parity-page/build.mjs --data parity.json --out site/<repo> [--results results.json] [--frames <dir>]
node --test tools/parity-page/
```

Serve `site/` over HTTP to follow the links between levels: a folder's link opens its `index.html` there. Every page reads
without scripts; `page.js` only shows a tapped result square's line on a touch screen, which shows no titles.

`build.mjs` also writes `summary.svg` and `summary-dark.svg`, the first page's rows as a picture for a README.
