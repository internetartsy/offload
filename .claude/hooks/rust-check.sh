#!/bin/sh
# PostToolUse (Edit|Write): after a Rust file in desktop/src-tauri changes,
# type-check the engine and its tests. Errors go back to Claude as a block
# reason so they get fixed before moving on. No auto-format: the code base
# doesn't follow rustfmt's layout and a formatter would rewrite whole files.
f=$(jq -r '.tool_response.filePath // .tool_input.file_path // empty')
case "$f" in
  */desktop/src-tauri/*.rs) ;;
  *) exit 0 ;;
esac
root="${f%%/desktop/src-tauri/*}/desktop/src-tauri"
out=$(cargo check --quiet --tests --message-format short --manifest-path "$root/Cargo.toml" 2>&1)
if [ $? -ne 0 ]; then
  errors=$(printf '%s\n' "$out" | grep -E "error|warning: unused" | head -20)
  jq -n --arg r "cargo check failed after editing $(basename "$f"):
$errors" '{decision: "block", reason: $r}'
fi
exit 0
