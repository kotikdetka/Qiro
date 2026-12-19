# Curated release notes

Before tagging `vX.Y.Z`, add `release-notes/vX.Y.Z.md` with the highlights you
want at the top of the release. `.github/workflows/release.yml` puts its
Markdown under "Что нового" with one link to every change since the previous
tag (mokaGram's layout), and copies the same text into `latest.json`
(`notes_markdown`) for the product page. Without the file, the release has
only the generated list of merged pull requests under "What's new".

Write plain Markdown without a top-level heading; the workflow adds the headings.
