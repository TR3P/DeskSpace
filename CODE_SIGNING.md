# Code-signing policy

**Status:** Desk Space public releases are unsigned. SignPath Foundation approval, artifact eligibility and production credentials are not confirmed. The Native AOT signing template is preparation only, not an active signing integration.

- Project owner / release approver: TR3P.
- Committers and reviewers: project maintainers listed by the owner; document actual handles before applying.
- Future requests must originate from reviewed, version-tagged public GitHub source and trusted GitHub-hosted builds.
- The intended signing target is the single first-party Native AOT DeskSpace.exe, subject to provider approval of the compiled runtime components and artifact restrictions.
- An authorized approver must review each production request. Verify the Authenticode signature, timestamp and expected publisher before packaging; recompute SHA-256 after signing. Never label an unsigned build as signed.
- Signing credentials belong only in protected GitHub Actions secrets and must not be available to pull-request builds.
- See [Privacy](PRIVACY.md).

See [SignPath preparation](docs/SIGNPATH.md). Only add Foundation attribution once approval has been granted.
