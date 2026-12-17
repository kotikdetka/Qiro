# codex/remove-conductor — drop the shadow-mode Qiro Conductor workflows

- Removed `qiro-conductor.yml` (the `shadow-reconcile` job, failing on every PR because the
  `qiro-control` issue no longer exists), plus `qiro-worker.yml`, `qiro-publisher.yml`,
  `qiro-notify.yml` and `.github/scripts/qiro-shadow-projection.sh`. They were the
  never-activated shadow-mode scaffolding of the conductor migration. None of them mutated
  anything, and none was a required check.
- `dashboard-data.yml` now triggers on `workflow_run` of `ci` only.
- Required checks are unchanged: `linux-fmt-clippy-test` and `macos-ui-build`.
