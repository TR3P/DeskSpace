#!/usr/bin/env bash
set -euo pipefail

die() { printf 'Error: %s\n' "$*" >&2; exit 1; }
usage() {
  cat <<'USAGE'
Usage: bash scripts/create-pr.sh [--preview] [--draft]
Create a PR from your current committed feature branch to the default branch.
--preview  Generate and show suggestions without pushing or creating a PR.
--draft    Create a draft PR instead of a ready-for-review PR.
USAGE
}
preview=false
draft=false
while (( $# )); do
  case "$1" in
    --preview) preview=true ;;
    --draft) draft=true ;;
    -h|--help) usage; exit 0 ;;
    *) die "Unknown option: $1" ;;
  esac
  shift
done

for tool in git gh codex python3; do
  command -v "$tool" >/dev/null || die "Install $tool in WSL first."
done
root=$(git rev-parse --show-toplevel) || die "Run this inside the repository."
cd "$root"
branch=$(git symbolic-ref --quiet --short HEAD) || die "Check out a feature branch, not a detached HEAD."
[[ -z "$(git status --porcelain)" ]] || die "Commit or stash all local changes first."
remote=$(git remote get-url origin) || die "Configure the origin remote."
push_remote=$(git remote get-url --push origin) || die "Configure the origin push remote."
# Accept ordinary GitHub HTTPS or SSH remotes; reject redirects to other hosts.
repo_from_url() {
  local url=$1
  if [[ $url =~ ^(https://github\.com/|git@github\.com:|ssh://git@github\.com/)([a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+)$ ]]; then
    local name=${BASH_REMATCH[2]}
    printf '%s\n' "${name%.git}"
  else
    return 1
  fi
}
repo=$(repo_from_url "$remote") || die "origin must be a GitHub HTTPS or SSH URL."
push_repo=$(repo_from_url "$push_remote") || die "origin push URL must be a GitHub URL."
[[ "${repo,,}" == "${push_repo,,}" ]] || die "origin fetch and push repositories differ."
gh auth status --hostname github.com >/dev/null 2>&1 || die "Run gh auth login first."
base=$(gh repo view "$repo" --json defaultBranchRef --jq '.defaultBranchRef.name')
[[ -n "$base" && "$base" != null ]] || die "Cannot determine default branch."
[[ "$branch" != "$base" ]] || die "Create a feature branch first; do not open a PR from $base."

# Refuse API-key auth. Strip common credential overrides from Codex subprocesses.
codex_local() {
  env -u OPENAI_API_KEY -u CODEX_API_KEY -u CODEX_ACCESS_TOKEN -u GH_TOKEN -u GITHUB_TOKEN codex "$@"
}
auth=$(codex_local login status 2>&1) || die "Run codex login using your ChatGPT account."
[[ "${auth,,}" == *chatgpt* && "${auth,,}" != *"api key"* ]] || die "Codex must be signed in with ChatGPT, not an API key."

git fetch --no-tags origin "+refs/heads/$base:refs/remotes/origin/$base"
head=$(git rev-parse HEAD)
base_sha=$(git rev-parse "refs/remotes/origin/$base")
merge_base=$(git merge-base "$base_sha" "$head") || die "Branches have no common history."
git diff --quiet "$merge_base" "$head" && die "No committed changes compared with $base."
existing=$(gh pr list --repo "$repo" --head "$branch" --state open --json url --jq '.[].url')
[[ -z "$existing" ]] || die "An open PR already exists: $existing (no changes made)."
prompt_path=.github/codex/pull-request.md
schema_path=.github/codex/pull-request.schema.json
[[ -f "$prompt_path" && -f "$schema_path" ]] || die "Missing Codex prompt or schema. Update your branch."
umask 077
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT

printf '\nRepository: %s\nBranch: %s -> %s\n\n' "$repo" "$branch" "$base"
git diff --stat "$merge_base" "$head"
# Analyze only immutable committed changes. Do not let the agent publish or edit.
prompt=$(cat "$prompt_path")
printf '\nGenerating PR suggestions using local Codex...\n' >&2
codex_local exec --model gpt-6.2-sol --sandbox read-only --output-schema "$schema_path" -o "$tmp/result.json" \
  "$prompt
Compare these immutable commits: merge base $merge_base; head $head.
Inspect git diff and git log for this exact range, not the working tree.
Do not run build/tests, execute repository scripts, modify files, call GitHub, or use external services." >/dev/null

# Only allow existing release-category labels and reject malformed or unsafe output.
gh api --paginate "repos/$repo/labels?per_page=100" --jq '.[].name' > "$tmp/existing-labels"
python3 - "$tmp" <<'PY'
import json, pathlib, sys
p = pathlib.Path(sys.argv[1])
try:
    result = json.loads((p / "result.json").read_text(encoding="utf-8"))
    title, body, label = (result[k] for k in ("title", "body", "label"))
    if not all(isinstance(x, str) for x in (title, body, label)):
        raise ValueError("Expected strings")
    title, body = title.strip(), body.strip()
    if not title or len(title) > 120 or "\n" in title or "\r" in title or not body or len(body) > 20000:
        raise ValueError("Invalid title or body length")
    if any(ord(c) < 32 and c not in "\n\t" or ord(c) == 127 for c in title + body):
        raise ValueError("Unexpected control character")
    allowed = {"enhancement", "bug", "performance", "documentation", "maintenance", "breaking-change", "none"}
    if label not in allowed:
        raise ValueError("Unexpected label")
except (OSError, ValueError, TypeError, KeyError) as exc:
    sys.exit(f"Invalid Codex response: {exc}; nothing was pushed.")
(p / "title").write_text(title, encoding="utf-8")
(p / "body").write_text(body + "\n", encoding="utf-8")
existing = set((p / "existing-labels").read_text(encoding="utf-8").splitlines())
(p / "label").write_text(label if label in existing and label != "none" else "", encoding="utf-8")
print(f"\nProposed title:\n{title}\n\nProposed description:\n{body}")
print(f"\nSuggested label: {label}" + (" (not present; will not apply)" if label != "none" and label not in existing else ""))
PY
if "$preview"; then
  printf '\nPreview only. No branch pushed or PR created.\n'
  exit 0
fi
printf '\nPush this commit and create the %s PR? [y/N] ' "$("$draft" && printf draft || printf ready-for-review)"
read -r answer || exit 0
[[ "$answer" == y || "$answer" == Y || "$answer" == yes || "$answer" == YES ]] || { echo "Canceled. Nothing pushed."; exit 0; }
[[ "$(git symbolic-ref --quiet --short HEAD)" == "$branch" && "$(git rev-parse HEAD)" == "$head" && -z "$(git status --porcelain)" ]] || die "Branch or worktree changed during review; rerun."
existing=$(gh pr list --repo "$repo" --head "$branch" --state open --json url --jq '.[].url')
[[ -z "$existing" ]] || die "An open PR already exists: $existing."
git push origin "$head:refs/heads/$branch"
args=(--repo "$repo" --base "$base" --head "$branch" --title "$(cat "$tmp/title")" --body-file "$tmp/body")
label=$(cat "$tmp/label")
[[ -z "$label" ]] || args+=(--label "$label")
if "$draft"; then args+=(--draft); fi
gh pr create "${args[@]}"
