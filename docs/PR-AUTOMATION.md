# Local pull request automation (WSL)

Install Git, GitHub CLI (`gh`), Python 3 and OpenAI Codex CLI in WSL. Sign in to GitHub with `gh auth login` and to Codex with `codex login` using your ChatGPT account. Check `codex login status`. The script uses your local Codex session (subscription usage limits apply); no OpenAI API key is requested.

Start from the latest main branch and create a feature branch. Make your changes and commit them before invoking the script. It intentionally refuses to stage or commit files on your behalf.

```bash
git switch main
git pull --ff-only
git switch -c feature/my-update
# Make changes, inspect git diff, and commit the intended files.
bash scripts/create-pr.sh --preview
bash scripts/create-pr.sh
```

The preview fetches the latest default branch and generates suggestions but does not push or open a PR. The normal command shows the title, Markdown description and suggested release category and asks for confirmation before pushing the reviewed commit and opening a ready-for-review PR. If the label exists in the repository it is applied; otherwise it is only suggested. If a PR is already open for your branch, the script stops instead of overwriting it.

Use `bash scripts/create-pr.sh --draft` to open a draft. Automatic Codex review may wait until you mark it ready. The Portable Windows build workflow builds and tests pull requests that change the app or its packaging. Pushes without a pull request are not built; run it by hand from Actions when needed. The local script neither merges PRs nor runs Windows builds, changes versions, creates tags or publishes releases.

Use only on a trusted repository and branch. Review generated content before approving it; never commit credentials, layout data or personal files. If Codex fails, reaches its usage limit, or returns invalid output, the script stops before pushing. If GitHub PR creation fails after a successful push, inspect the branch/PR on GitHub before rerunning. Existing labels and the PR text can be edited manually in GitHub.
