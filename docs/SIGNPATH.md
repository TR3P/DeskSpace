# SignPath Foundation preparation

Desk Space is not yet represented as approved for Foundation signing. This setup is an integration template, not credentials or a guarantee of eligibility or SmartScreen reputation.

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
- Create an artifact configuration for the GitHub Actions ZIP using the contents of `signpath/artifact-configuration.xml`. Its root ZIP contains exactly the publish files (no wrapper directory). It signs only DeskSpace.exe, DeskSpace.dll and DeskSpace.Core.dll with Authenticode; each must have product name Desk Space and product version matching the tag. The `version` parameter is supplied by Actions. Validate the XML and the actual artifact in SignPath before production use.
- In GitHub Settings > Secrets and variables > Actions, create the following **repository secret** and **variables** (use the actual values from SignPath, not examples):

| Kind | Name | Value |
| --- | --- | --- |
| Secret | SIGNPATH_API_TOKEN | Scoped SignPath API token from approved setup |
| Variable | SIGNPATH_ORGANIZATION_ID | Approved organization ID |
| Variable | SIGNPATH_PROJECT_SLUG | Approved project slug |
| Variable | SIGNPATH_SIGNING_POLICY_SLUG | Approved production policy slug |
| Variable | SIGNPATH_ARTIFACT_CONFIGURATION_SLUG | Approved artifact configuration slug |

Never commit the token or private certificates. Keep PR workflows unprivileged. Restrict release workflow and tag modifications to trusted maintainers; revoke or rotate exposed credentials immediately.

## First signing request

Test the integration with the approved test policy if offered. Production signing must be performed using the Foundation-approved production policy and trusted GitHub workflow.

```powershell
gh workflow run release.yml --ref v0.3.4 -f sign=true
```

Review the request in SignPath and confirm the precise tag, source commit, artifact and intended version. Approve through the configured policy. The workflow retrieves signed files, validates their metadata and Authenticode signatures, packages them with a checksum and creates a draft prerelease. Verify the actual publisher and all signatures before publishing.

The template has not been exercised against a live SignPath organization; check the provider's onboarding settings and returned artifact structure with a test request. Signing improves publisher verification but does not guarantee immediate SmartScreen acceptance.

References: [official action](https://github.com/SignPath/github-action-submit-signing-request), [artifact configuration syntax](https://docs.signpath.io/artifact-configuration/syntax), [Foundation application](https://signpath.org/apply).

## Portable single-file bundle

The standalone self-contained executable is unsigned. It embeds Microsoft .NET components; obtain SignPath approval for an appropriate bundle artifact configuration before signing it. The existing workflow continues to sign only the first-party framework-dependent PE files.
