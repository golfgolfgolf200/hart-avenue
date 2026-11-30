#!/usr/bin/env bash
set -e
VER="$1"
PREV="$2"
cd ~/projects/hart-avenue
rm -f main '^C' $'\x03'
git add -A && git diff --cached --quiet || (git commit -m "Clean up stray files for v$VER" && git push)
RUN_ID=$(gh run list -L 4 --repo golfgolfgolf200/hart-avenue --json databaseId,headBranch --jq ".[] | select(.headBranch==\"v$VER\") | .databaseId" | head -n1)
[ -n "$RUN_ID" ] && gh run watch "$RUN_ID" --repo golfgolfgolf200/hart-avenue
gh release edit "v$VER" --draft=false --repo golfgolfgolf200/hart-avenue
cd ~/projects/gameradiodb.com
sed -i "s/${PREV//./\\.}/$VER/g" src/app/browser/page.tsx src/app/api/browser/latest.json/route.ts
git add src/app/browser/page.tsx src/app/api/browser/latest.json/route.ts
git diff --cached --quiet || (git commit -m "Sync Hart Avenue release endpoint to v$VER" && git push)
./scripts/deploy.sh
mkdir -p ~/Downloads/hart-avenue && cd ~/Downloads/hart-avenue
gh release download "v$VER" --pattern "*.deb" --pattern "SHA256SUMS.txt" --clobber --repo golfgolfgolf200/hart-avenue
sudo dpkg -i "Hart.Avenue_${VER}_amd64.deb"
curl -s https://gameradiodb.com/api/browser/latest.json | grep -o '"version":"[^"]*"'
