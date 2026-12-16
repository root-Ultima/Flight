# Release checklist

- [ ] Match package versions, changelog, screenshots and feature descriptions to the candidate commit.
- [ ] Run the verification script and review Windows, macOS and Linux CI logs, including the worker.
- [ ] Reproduce live regressions and publish the results separately from offline tests.
- [ ] Review new dependencies, licenses, bundled assets, source obligations and third-party notices for each target.
- [ ] Inspect the artifact list for unexpected binaries, credentials, profiles or test output.
- [ ] Check cold launch without another browser installed and with no existing settings.
- [ ] Smoke-test native scaling, keyboard controls, resizing, offline behavior and shutdown.
- [ ] Confirm sandbox coverage, permission boundaries and recovery before offering general browsing.
- [ ] Choose release rights, sign packages, publish hashes and document rollback.

CI builds are development artifacts. A passing build does not authorize distribution.
