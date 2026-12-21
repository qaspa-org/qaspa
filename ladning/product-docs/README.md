# Qaspa documentation site

This static VitePress site uses the documentation layout, CSS and brand tokens from `777genius/agent-teams-ai`, revision `2b9920f7bae0d25237592d95a96012556858a80c`, adapted for Qaspa. Those donor files are licensed under the AGPL-3.0 in `LICENSE.agent-teams`; their source is in this directory. Qaspa documentation remains governed by the repository's own licensing.

Install with `npm ci` and run `npm run build` from a Git checkout. The build reads the listed repository Markdown files from the checkout's committed `HEAD` into an ignored generated tree, labels each page with that commit and rewrites relative file links to that revision. Commit source-document edits before previewing them. Deployments are snapshots: rebuild and redeploy to publish later changes. The selected pages are not a release-readiness claim. Use `npm run preview` to preview the static build.
