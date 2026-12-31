# OfferSteps development

Read [the product plan](docs/plan.md) and [technical design](docs/architecture.md)
before changing the application. Keep README.md unchanged unless the owner
explicitly requests edits. Write code, comments and development docs in English.
Put additional documentation in docs/.

Keep user data local. Use synthetic fixtures in tests. Never commit personal
records, databases, secrets, temporary files or generated builds.

## Local Git

Use the owner's existing local Git identity. Check `git config user.name`,
`git config user.email`, `git var GIT_AUTHOR_IDENT` and
`git var GIT_COMMITTER_IDENT` before committing. If the owner identity is
missing or inconsistent, stop committing and ask the owner. Never change the
identity without permission. Only the owner may be author and committer.

Review the diff and run relevant checks. Commit each completed task and each
independent fix separately with an English Conventional Commit subject.
Do not include co-authors, tool attribution, generated signatures, AI mentions
or metadata. Verify `git log -1 --format=fuller` before publication.
Do not rewrite history without approval.

## Checks

Run from the repository root:

```sh
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```
