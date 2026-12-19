#!/usr/bin/env bash
set -euo pipefail

# Updates the Homebrew Cask definition in blue1st/homebrew-taps.
# Expected environment variables:
#   HOMEBREW_TAP_TOKEN: GitHub App installation token or PAT with write access to blue1st/homebrew-taps
# Optional environment variables:
#   APP_VERSION: Version string (e.g. "0.1.0" or "v0.1.0"). Defaults to package.json version.
#   DMG_DIR: Directory to search for the built universal DMG. Defaults to current directory.

TAP_REPO="blue1st/homebrew-taps"
CASK_NAME="vibe-key-configurer"
PACKAGE_JSON="package.json"
DMG_DIR="${DMG_DIR:-.}"

if [[ -z "${HOMEBREW_TAP_TOKEN:-}" ]]; then
  echo "Error: HOMEBREW_TAP_TOKEN is not set." >&2
  exit 1
fi

if [[ -n "${APP_VERSION:-}" ]]; then
  VERSION="${APP_VERSION#v}"
else
  VERSION="$(node -p "require('./${PACKAGE_JSON}').version")"
fi

echo "Updating Homebrew Cask '${CASK_NAME}' to version ${VERSION}..."

DMG_FILE="$(find "${DMG_DIR}" -maxdepth 2 -name "*_universal.dmg" -print -quit)"
if [[ -z "${DMG_FILE}" ]]; then
  DMG_FILE="$(find "${DMG_DIR}" -maxdepth 2 -name "*.dmg" -print -quit)"
fi

if [[ -z "${DMG_FILE}" ]]; then
  echo "Error: Could not find DMG file in ${DMG_DIR}" >&2
  exit 1
fi

DMG_NAME="$(basename "${DMG_FILE}")"
SHA256="$(shasum -a 256 "${DMG_FILE}" | awk '{print $1}')"

echo "Found DMG: ${DMG_NAME}"
echo "DMG SHA256: ${SHA256}"

TMP_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "${TMP_DIR}"
}
trap cleanup EXIT

git clone "https://x-access-token:${HOMEBREW_TAP_TOKEN}@github.com/${TAP_REPO}.git" "${TMP_DIR}"

mkdir -p "${TMP_DIR}/Casks"
CASK_FILE="${TMP_DIR}/Casks/${CASK_NAME}.rb"

cat <<EOF > "${CASK_FILE}"
cask "${CASK_NAME}" do
  version "${VERSION}"
  sha256 "${SHA256}"

  url "https://github.com/blue1st/VibeKey-Configurer/releases/download/v#{version}/${DMG_NAME}"
  name "VibeKey Configurer"
  desc "Open-source local configurator, resident driver, and AI Hooks LED controller for Ulanzi AU05 Vibe Key"
  homepage "https://github.com/blue1st/VibeKey-Configurer"

  depends_on macos: ">= :monterey"

  app "VibeKey Configurer.app"

  caveats <<~EOS
    VibeKey Configurer is not notarized. If macOS blocks it from running, execute:
      xattr -cr "/Applications/VibeKey Configurer.app"
  EOS

  zap trash: [
    "~/Library/Application Support/dev.local.vibekey-configurer",
    "~/Library/Preferences/dev.local.vibekey-configurer.plist",
    "~/Library/Saved Application State/dev.local.vibekey-configurer.savedState",
  ]
end
EOF

cd "${TMP_DIR}"
git config user.name "github-actions[bot]"
git config user.email "github-actions[bot]@users.noreply.github.com"
git add "Casks/${CASK_NAME}.rb"
if git diff --cached --quiet; then
  echo "No changes to commit."
else
  git commit -m "Update ${CASK_NAME} to v${VERSION}"
  git push origin main
  echo "Homebrew tap updated successfully!"
fi
