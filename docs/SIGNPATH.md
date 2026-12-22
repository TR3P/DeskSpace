# SignPath Foundation preparation

Desk Space is not approved or configured for Foundation signing as far as the repository records show. The v0.3.10 public release remains unsigned. This is a preparation guide, not an active integration or a guarantee of eligibility or SmartScreen reputation.

## Apply

1. Publish the repository source, MIT license, accurate privacy statement and maintainer details.
2. Publish an accurately labeled unsigned preview first and build a public project history; the Foundation requires a project to have already been released in the form to be signed. SignPath Foundation evaluates eligible open-source projects, including project reputation and its published terms.
3. Review [Foundation terms](https://signpath.org/terms) and [apply](https://signpath.org/apply).
4. Provide the public repository URL, project description, license, release workflow URL, and actual owner/committer/approver information. Enable two-factor authentication for relevant accounts.

Suggested description: Desk Space is a lightweight Windows 11 desktop organizer written in C# using Win32/GDI+. It creates named visual regions around existing Explorer icons and allows users to arrange desktop items without replacing the native shell. Its application data is local and the project has no intended telemetry or cloud service.

Only after approval, add the Foundation's required attribution to README and other applicable release information: “Free code signing provided by SignPath.io, certificate by SignPath Foundation”. Update CODE_SIGNING.md with the actual signing status and include a Code signing policy link on the README and each download/release page. Follow any additional requirements provided during onboarding.

## Configure once approved

- Follow [SignPath's GitHub integration guide](https://docs.signpath.io/trusted-build-systems/github) to associate the public repository and release workflow with the approved project. Follow the provider's current instructions for trusted artifact provenance and production policy approvals.
- Pin reviewed GitHub Actions versions to full commit SHAs before approving the workflow for signing.
- Create the approved project and production signing policy, and assign the actual trusted submitters and approvers. Prefer independently reviewed requests when possible.
- Confirm the Foundation permits the Native AOT executable with its compiled .NET components. Validate the proposed `signpath/artifact-configuration.xml` against a GitHub Actions ZIP containing exactly DeskSpace.exe at its root. Restrict Authenticode signing to that file, product name Desk Space and product version matching the tag. The configuration is untested.
- In GitHub Settings > Secrets and variables > Actions, create the following **repository secret** and **variables** (use the actual values from SignPath, not examples):

| Kind | Name | Value |
| --- | --- | --- |
| Secret | SIGNPATH_API_TOKEN | Scoped SignPath API token from approved setup |
| Variable | SIGNPATH_ORGANIZATION_ID | Approved organization ID |
| Variable | SIGNPATH_PROJECT_SLUG | Approved project slug |
| Variable | SIGNPATH_SIGNING_POLICY_SLUG | Approved production policy slug |
| Variable | SIGNPATH_ARTIFACT_CONFIGURATION_SLUG | Approved artifact configuration slug |

Never commit the token or private certificates. Keep PR workflows unprivileged. Restrict release workflow and tag modifications to trusted maintainers; revoke or rotate exposed credentials immediately.

## Future integration (not enabled in v0.3.10)

After provider approval, update the Native AOT portable draft workflow with an explicit signed mode. Build and smoke-test the exact reviewed tag on GitHub-hosted Windows runners. Upload only the unsigned executable as signing input, submit it using the official SignPath action, and require manual approval. Download the returned binary and verify the expected publisher, timestamp, Authenticode validity and product/version metadata. Only then regenerate its SHA-256 checksum and assemble the existing four release assets with notices and the exact source archive. Signing failures must stop the workflow without an unsigned fallback.

Test the integration with an approved test policy before production use. Preserve the existing manual draft-publication approval; no existing release or tag may be replaced. Signing improves publisher verification but does not guarantee immediate SmartScreen acceptance.

References: [official action](https://github.com/SignPath/github-action-submit-signing-request), [artifact configuration syntax](https://docs.signpath.io/artifact-configuration/syntax), [Foundation application](https://signpath.org/apply).
