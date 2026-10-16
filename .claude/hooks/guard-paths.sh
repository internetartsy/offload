#!/bin/sh
# PreToolUse (Edit|Write|NotebookEdit): refuse writes that could leak a secret
# or touch footage.
#  - secrets: .env files (not .env.example), OAuth client secrets, credentials,
#    private keys and certificates
#  - footage: anything inside Offload's save folders (CLAUDE.md rule 3), read
#    from the app's own settings plus the default ~/Movies/Offload
f=$(jq -r '.tool_input.file_path // .tool_input.notebook_path // empty')
[ -z "$f" ] && exit 0

deny() {
  jq -n --arg r "$1" '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "deny", permissionDecisionReason: $r}}'
  exit 0
}

name=$(basename "$f")
case "$name" in
  .env.example|.env.sample) ;;
  .env|.env.*) deny "Blocked: $name holds secrets. Put examples in .env.example and keep real values out of the repo." ;;
  client_secret*.json|*credentials*.json|*.pem|*.p12|*.key) deny "Blocked: $name looks like a credential or key. Cloud secrets belong in the OS keychain, never in files Claude writes." ;;
esac

settings="$HOME/Library/Application Support/app.offload.desktop/settings.json"
folders="$HOME/Movies/Offload"
if [ -f "$settings" ]; then
  folders="$folders
$(jq -r '[.destination] + (.recent // []) | .[] | select(. != null)' "$settings" 2>/dev/null)"
fi
printf '%s\n' "$folders" | while IFS= read -r dir; do
  [ -z "$dir" ] && continue
  case "$f" in
    "$dir"/*|"$dir") echo "$dir" ;;
  esac
done | head -1 | {
  read -r hit
  [ -n "$hit" ] && deny "Blocked: $f is inside the footage save folder $hit. Never write, overwrite or delete files there."
  exit 0
}
