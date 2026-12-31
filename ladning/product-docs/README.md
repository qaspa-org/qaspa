# Qaspa documentation site

This static VitePress site uses the documentation layout, CSS and brand tokens from `777genius/agent-teams-ai`, revision `2b9920f7bae0d25237592d95a96012556858a80c`, adapted for Qaspa. Those donor files are licensed under the AGPL-3.0 in `LICENSE.agent-teams`; their source is in this directory. Qaspa documentation remains governed by the repository's own licensing.

Install with `npm ci` and run `npm run build` from a Git checkout. The build reads the listed repository Markdown files from the checkout's committed `HEAD` into an ignored generated tree, labels each page with that commit and rewrites relative file links to that revision. Commit source-document edits before previewing them. Deployments are snapshots: rebuild and redeploy to publish later changes. The selected pages are not a release-readiness claim. Use `npm run preview` to preview the static build.

## Add or update a page

- Write an introduction in `guide/` with a descriptive H1, a unique frontmatter `description` and a link to the next useful task. Add its route to the appropriate section in `scripts/pages.ts`. Keep `README.md` for maintainers.
- For a repository snapshot, edit its original file. Register new sources in `scripts/pages.ts` and the path filters in `.github/workflows/qaspa-product-docs.yml`. Never edit `reference/generated/` directly.
- Use a fenced `mermaid` flowchart with a short text alternative after the language name. The build renders the diagram as a static SVG. Explain decisions and commands in the surrounding text too.
- When a network changes, review the home page, network status, versioned routes and the three source guides against the published joining instructions. Preserve previous links and fragments.

## Discovery and publishing

The build checks sidebar coverage against the sitemap, unique titles and descriptions, canonical links and indexing directives. The three legacy guide URLs redirect to the public guides. Those aliases and the error page stay out of the sitemap.

Publish the entire `.vitepress/dist/` from the accepted revision. Serve clean paths from the corresponding HTML files and return HTTP 404 for unknown paths. Check the live `/robots.txt`, `/sitemap.xml` and a guide with `curl -I`. A hosting-level `X-Robots-Tag: noindex` can override the page settings.

The production workflow publishes changes from protected `master` using the shared site map in `scripts/web/sites.json` when `QASPA_WEB_AUTODEPLOY_ENABLED` is `true` and the production environment is configured; otherwise it only builds. The public `/deployment-sha.txt` identifies the published commit and is served without caching. A permitted maintainer can select `docs` in the Qaspa web production workflow. Follow the [deployment and rollback runbook](../../docs/deployment/WEB_AUTODEPLOY.md), including its publication freeze, before restoring an existing release.
