# Releasing Offload

A runbook for publishing signed installers and updating the website. CI is in
`.github/workflows/build.yml`.

## When to use it

You have tested changes on `main` (Rust tests pass, and a signed local build
copied files from a real camera) and want people to download them.

## Prerequisites (one-time)

| Need | Why | Where |
| --- | --- | --- |
| GitHub Actions billing in good standing | CI builds every installer | GitHub → Settings → Billing & plans |
| Apple Developer account + **Developer ID Application** certificate | No Gatekeeper warning; Bluetooth and Local Network permission that sticks | developer.apple.com → Certificates |
| Apple app-specific password | Notarization | appleid.apple.com → Sign-In and Security |
| Windows code-signing certificate | No "unknown publisher" warning in SmartScreen | A certificate authority, or Azure Trusted Signing |
| Public downloads | Visitors can't download from a private repo | Make the repo public, or host the files elsewhere |

Repository secrets (Settings → Secrets and variables → Actions):

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE` | `base64 -i DeveloperID.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | Password of that `.p12` export |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID` / `APPLE_PASSWORD` | Apple ID and its app-specific password |
| `APPLE_TEAM_ID` | 10-character team id |
| `WINDOWS_CERTIFICATE` | `base64` of the `.pfx` |
| `WINDOWS_CERTIFICATE_PASSWORD` | Its password |

Without these secrets, pushes and pull requests still build unsigned
installers. A `v*` tag fails on purpose, so an unsigned release never ships.

## Steps

1. **Bump the version** in `desktop/package.json`, `desktop/src-tauri/Cargo.toml`,
   `desktop/src-tauri/tauri.conf.json` and `website/src/lib/content.js`
   (`downloads.version`). Commit to `main`.
2. **Check `main` is green.** The push runs the build workflow on all three
   systems.
3. **Tag and push:**
   ```bash
   git tag v2.0.1
   git push origin v2.0.1
   ```
4. **Watch the run.** Each build job signs. macOS also notarizes and staples
   the app and the DMG, then verifies signatures. The `release` job then
   publishes `Offload.dmg`, `Offload-Setup.exe`, `offload_amd64.deb` and
   `Offload.AppImage` to a GitHub Release.
5. **Smoke-test the published files** on a clean Mac: download `Offload.dmg`,
   open it (no warning should appear), connect a camera and copy one clip.
6. **Update the website** if copy or version changed:
   ```bash
   cd website && npm run build && vercel deploy --prod
   ```
   Download links use `releases/latest/download/<file>`, so they follow the
   newest release with no website change.

## Rollback

- **A bad release:** on GitHub, open the release → Edit → mark it as a
  pre-release, or delete it. `latest/download` links then point back to the
  previous release. Then delete the tag:
  `git push --delete origin v2.0.1 && git tag -d v2.0.1`.
- **A bad website deploy:** Vercel dashboard → the project → Deployments →
  pick the previous one → **Promote to Production**, or run
  `vercel rollback` from `website/`.

## If something fails

| Symptom | Likely cause |
| --- | --- |
| Tag build stops at "Refuse to release unsigned installers" | Signing secrets missing |
| Notarization rejected | Certificate isn't a *Developer ID Application* certificate, or the app-specific password is wrong. `xcrun notarytool log <id>` in the run output says which file and why |
| Windows "Check signatures" fails | Wrong `.pfx` password, or a hardware-bound certificate that can't be exported. Switch the step to Azure Trusted Signing |
| Jobs never start, "payments have failed" | GitHub billing |
| Installed release can't see the camera | Bluetooth or Local Network permission not allowed. See [`ARCHITECTURE.md`](ARCHITECTURE.md#diagnosing-a-failed-connection) |
