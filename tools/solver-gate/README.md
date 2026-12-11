# Solver CI acceptance gate

This workflow only establishes offline correctness of a Solver commit. It runs the
frozen fixtures, named Rust witnesses, and independent public weighted turn
oracle. It does not certify wide performance, Windows commit memory, or release
readiness. The receipt validator is available separately for physical Windows
evidence; the GitHub job never treats cloud results as such evidence.

The normal pull-request job reads `generation_gate.py`, `cloud-lock.json`, and
the guard unit tests from the checked-out **base commit**, not from the proposed
revision. A missing or partial trusted guard fails the job. Only the original
same-repository `ci/solver-gate-bootstrap` PR, based on the exact public commit
`81f64232a3d99354a5b6b312a77cee13110ff964`, can use its candidate guard when the
base guard directory does not yet exist. That one-time run proves the proposed
gate executes, not that main was already enforcing it. After merge the bootstrap
base SHA does not match, so the fallback is unavailable.

This uses the least-privilege `pull_request` event, read-only contents, no passed
secrets, no persisted Git credentials, a pinned checkout Action, and Rust 1.85.1.
As with a PR-defined workflow, a change to the workflow itself still needs
independent maintainer review; a same-named check is not proof that the workflow
was unchanged. Do not mark the check required before observing a real successful
run; this change creates no ruleset and alters no GitHub repository settings.
