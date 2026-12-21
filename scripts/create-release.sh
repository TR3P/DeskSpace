#!/usr/bin/env bash
set -euo pipefail
die() { printf 'Error: %s\n' "$*" >&2; exit 1; }
usage() {
  cat <<'USAGE'
Usage: ./scripts/create-release.sh vX.Y.Z [--preview] [--resume]
Version metadata must already match on the reviewed remote default branch.
--preview  Generate notes without creating a tag or starting a workflow.
--resume   Reuse an existing matching tag if no release exists (retry only).
USAGE
}
if [[ "${1:-}" == --help || "${1:-}" == -h ]]; then usage; exit 0; fi
tag=${1:-}
[[ "$tag" =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || { usage >&2; exit 1; }
shift
preview=false
resume=false
while (( $# )); do
  case "$1" in --preview) preview=true ;; --resume) resume=true ;; *) die "Unknown option: $1" ;; esac
  shift
done
for tool in git gh codex python3; do command -v "$tool" >/dev/null || die "Install $tool first."; done
cd "$(git rev-parse --show-toplevel)" || die "Run inside the repository."
[[ -z "$(git status --porcelain)" ]] || die "Commit or stash local changes first."
branch=$(git symbolic-ref --quiet --short HEAD) || die "Check out the default branch."
repo_from_url() {
  local url=$1
  [[ $url =~ ^(https://github\.com/|git@github\.com:|ssh://git@github\.com/)([a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+)$ ]] || return 1
  local name=${BASH_REMATCH[2]}
  printf '%s\n' "${name%.git}"
}
repo=$(repo_from_url "$(git remote get-url origin)") || die "origin must be a GitHub remote."
push_repo=$(repo_from_url "$(git remote get-url --push origin)") || die "origin push URL must be a GitHub remote."
[[ "${repo,,}" == "${push_repo,,}" ]] || die "Fetch and push repos differ."
gh auth status --hostname github.com >/dev/null 2>&1 || die "Run gh auth login."
base=$(gh repo view "$repo" --json defaultBranchRef --jq '.defaultBranchRef.name')
[[ -n "$base" && "$branch" == "$base" ]] || die "Switch to the default branch ($base)."
git fetch --tags origin "+refs/heads/$base:refs/remotes/origin/$base"
head=$(git rev-parse HEAD)
[[ "$head" == "$(git rev-parse "refs/remotes/origin/$base")" ]] || die "Local branch must exactly match origin/$base. Pull reviewed changes first."

# Check committed version metadata before any tag or AI call.
python3 - "$tag" <<'PY'
import sys, xml.etree.ElementTree as ET
version = sys.argv[1][1:]
if ET.parse("Directory.Build.props").findtext("./PropertyGroup/Version") != version:
    sys.exit("Version mismatch in Directory.Build.props. Prepare and merge a version-update PR first.")
for path in ("src/DeskSpace.Win32/app.manifest", "src/DeskSpace/app.manifest"):
    identity = ET.parse(path).find("{urn:schemas-microsoft-com:asm.v1}assemblyIdentity")
    if identity is None or identity.get("version") != version + ".0":
        sys.exit("Version mismatch in " + path)
PY
[[ -f .github/workflows/portable-release.yml ]] || die "Release workflow missing; update your branch."
umask 077
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
release_list() { gh api --paginate "repos/$repo/releases?per_page=100" --jq '.[] | [.tag_name, .draft] | @tsv'; }
release_list > "$tmp/releases"
previous=$(python3 - "$tag" "$tmp/releases" <<'PY'
import re, sys
from pathlib import Path
tag, path = sys.argv[1:]
def key(s):
    return tuple(map(int, s[1:].split(".")))
published = []
for line in Path(path).read_text().splitlines():
    name, draft = line.split("\t")
    if name == tag:
        sys.exit("A release or draft already exists for this tag; refusing to modify it.")
    if draft == "false" and re.fullmatch(r"v\d+\.\d+\.\d+", name):
        published.append(name)
if published:
    latest = max(published, key=key)
    if key(tag) <= key(latest):
        sys.exit("Requested version must be greater than the newest published version.")
    print(latest)
PY
)
remote_tag=$(git ls-remote --tags origin "refs/tags/$tag" "refs/tags/$tag^{}")
if "$resume"; then
  [[ -n "$remote_tag" ]] || die "--resume requires an existing remote tag."
  [[ "$(git rev-parse "refs/tags/$tag^{commit}")" == "$head" ]] || die "Existing tag does not point to the current reviewed commit."
else
  [[ -z "$remote_tag" ]] && ! git show-ref --verify --quiet "refs/tags/$tag" || die "Tag already exists. Use --resume only to retry an unpublished release."
fi
range="$head"
if [[ -n "$previous" ]]; then
  prior=$(git rev-parse "refs/tags/$previous^{commit}") || die "Previous release tag missing."
  git merge-base --is-ancestor "$prior" "$head" || die "Previous release must be an ancestor of this commit."
  [[ "$prior" != "$head" ]] || die "No new commits since previous release."
  range="$prior..$head"
fi
codex_local() { env -u OPENAI_API_KEY -u CODEX_API_KEY -u CODEX_ACCESS_TOKEN -u GH_TOKEN -u GITHUB_TOKEN codex "$@"; }
auth=$(codex_local login status 2>&1) || die "Run codex login with ChatGPT."
[[ "${auth,,}" == *chatgpt* && "${auth,,}" != *"api key"* ]] || die "Codex must use ChatGPT authentication."
prompt=$(cat .github/codex/release-notes.md)
printf '\nPreparing %s from %s (%s)\nPrevious published release: %s\n' "$tag" "$base" "$head" "${previous:-none}"
codex_local exec --model gpt-6.2-sol --sandbox read-only --output-schema .github/codex/release-notes.schema.json -o "$tmp/result.json" "$prompt
Version: $tag. Committed range for git log/diff: $range. For an initial release, inspect the committed tree and history. Do not run tests or modify files." >/dev/null
python3 - "$tmp" "$tag" <<'PY'
import json, pathlib, sys
p, tag = pathlib.Path(sys.argv[1]), sys.argv[2]
try:
    result = json.loads((p / "result.json").read_text(encoding="utf-8"))
    title, notes = result["title"].strip(), result["notes"].strip()
    if not title or len(title) > 120 or "\n" in title or "\r" in title or not notes or len(notes.encode()) > 12000:
        raise ValueError("Invalid title or notes length")
    if any((ord(c) < 32 and c not in "\n\t") or ord(c) == 127 for c in title + notes):
        raise ValueError("Unexpected control character")
    if tag not in title:
        title = f"{tag} — {title}"
    if len(title) > 120:
        raise ValueError("Title too long after adding version")
    (p / "dispatch.json").write_text(json.dumps({"title": title, "notes": notes}), encoding="utf-8")
    print(f"\nProposed release title:\n{title}\n\nProposed release notes:\n{notes}")
except (OSError, ValueError, AttributeError, KeyError, TypeError) as e:
    sys.exit(f"Invalid Codex response: {e}; no tag created.")
PY
if "$preview"; then echo "Preview only. No tag pushed or workflow started."; exit 0; fi
printf '\nPush/reuse %s and trigger an unsigned DRAFT prerelease? [y/N] ' "$tag"
read -r answer || exit 0
[[ "$answer" == y || "$answer" == Y || "$answer" == yes || "$answer" == YES ]] || { echo "Canceled. No remote writes."; exit 0; }
git fetch --no-tags origin "+refs/heads/$base:refs/remotes/origin/$base"
[[ "$(git rev-parse HEAD)" == "$head" && "$(git symbolic-ref --short HEAD)" == "$base" && "$(git rev-parse "refs/remotes/origin/$base")" == "$head" && -z "$(git status --porcelain)" ]] || die "Branch changed during preview. Rerun."
release_list > "$tmp/releases"
if cut -f1 "$tmp/releases" | grep -Fxq "$tag"; then die "A release appeared during preview; refusing to modify it."; fi
if ! "$resume"; then
  [[ -z "$(git ls-remote --tags origin "refs/tags/$tag")" ]] || die "Remote tag appeared during preview."
  git tag -a "$tag" "$head" -m "Desk Space $tag"
  git push origin "refs/tags/$tag:refs/tags/$tag"
else
  [[ "$(git ls-remote --tags origin "refs/tags/$tag" "refs/tags/$tag^{}")" == "$remote_tag" ]] || die "Remote tag changed during preview."
fi
if ! gh workflow run portable-release.yml --repo "$repo" --ref "$tag" --json < "$tmp/dispatch.json"; then
  die "Workflow dispatch failed; inspect Actions before retrying with --resume. Tag was not deleted."
fi
printf '\nDraft build requested. Check https://github.com/%s/actions/workflows/portable-release.yml\nReview and publish manually only after testing.\n' "$repo"
