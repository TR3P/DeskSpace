# Code-signing policy

**Status:** signing integration prepared; SignPath Foundation approval and production credentials are not yet confirmed. Unsigned artifacts must be labeled as such.

- Project owner / release approver: TR3P
- Committers and reviewers: project maintainers listed by the repository owner; document actual handles before applying.
- Signing requests originate from the project's reviewed, version-tagged public GitHub source, using the Windows release workflow.
- Only the three first-party PE files in the x64 framework-dependent package may be signed; the artifact configuration restricts product name and release version.
- An authorized approver reviews each production request. Release packages must pass signature verification; unsigned builds may never be presented as signed.
- SignPath credentials are stored only in GitHub Actions secrets and are not available to pull-request builds.
- Desk Space does not intentionally transfer user data to the developer or a third party; see [Privacy](PRIVACY.md).

See [SignPath setup](docs/SIGNPATH.md) for application and integration instructions. Add the required SignPath acknowledgment only once the Foundation grants approval.
