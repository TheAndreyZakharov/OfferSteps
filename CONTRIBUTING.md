# Contributing to OfferSteps

Follow the [development setup](docs/development.md) and the
[technical design](docs/architecture.md). Keep the desktop application usable
offline and avoid introducing runtime downloads or external services.

Keep changes small. Cover data migrations with preservation tests and analytics
with synthetic records for skipped, repeated and unfinished stages. Verify
keyboard access, reduced motion and both color schemes for UI changes.
Run the [local checks](AGENTS.md#checks) before submitting changes.

Use English Conventional Commit messages. Exclude personal data, generated
builds, logs and database files. Never use real application records in screenshots.
