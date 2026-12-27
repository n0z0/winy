#!/usr/bin/env bash
# The release steps of .github/workflows/release.yml that need no Windows. Needs bash and OpenSSL 3.
#   ci-release.sh keygen                  once, on your own PC: a new update key. The private half goes to
#                                         ~/.winy/update-signing.key, the public half to update-key.pub (commit that one)
#   ci-release.sh check-key               the key in $UPDATE_SIGNING_KEY is the private half of update-key.pub
#   ci-release.sh next-version            the version after the highest v* tag; Cargo.toml's own when that is higher (a manual
#                                         bump). Without any tag: the one after Cargo.toml's
#   ci-release.sh throwaway               for a rehearsal: a key nobody keeps. Its public half replaces update-key.pub in this
#                                         checkout, the private half goes to stdout
#   ci-release.sh source [version]        the commit to build: HEAD, or that of an earlier release which is to go out again
#                                         ("latest" = the last one)
#   ci-release.sh critical <version>      the mark for the manifest (src/update/manifest.rs) when this release closes a hole that must
#                                         not stay open: CRITICAL=true, or "[critical]" in a commit since the last release. Without
#                                         one, that of the last release goes on, so a PC that skipped that one still hears of it
#   ci-release.sh files <dir>             what goes into the release, one path per line: without the list of libraries if there is none
#   ci-release.sh sign <version> <dir>    writes manifest.txt and manifest.sig next to <dir>/Winy.exe
# The key file is the one tools/winy-sign uses: the 32 byte ed25519 seed in hex.
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077

fail() { echo "ci-release: $*" >&2; exit 1; }
unhex() { sed 's/../\\x&/g' | xargs -0 printf '%b'; }
tohex() { od -An -v -tx1 | tr -d ' \n'; }
# PKCS#8 header of an ed25519 key, then the seed
pem() { { printf '302e020100300506032b657004220420%s' "$1" | unhex; } | openssl pkey -inform DER -out "$2" 2>/dev/null; }
public() { openssl pkey -in "$1" -pubout -outform DER | tail -c 32 | tohex; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

load_key() {
    local seed
    seed=$(printf '%s' "${UPDATE_SIGNING_KEY:-}" | tr -d ' \r\n')
    [ -n "$seed" ] || fail "the secret UPDATE_SIGNING_KEY is not set (Settings > Secrets and variables > Actions)"
    [[ $seed =~ ^[0-9a-fA-F]{64}$ ]] || fail "UPDATE_SIGNING_KEY is not a key: 64 hex digits expected"
    pem "$seed" "$tmp/key.pem" || fail "UPDATE_SIGNING_KEY cannot be read"
    # a release signed with another key would be refused by every installed copy
    [ "$(public "$tmp/key.pem")" = "$(tr -d ' \r\n' < update-key.pub)" ] || fail "UPDATE_SIGNING_KEY does not belong to update-key.pub"
}

case "${1:-}" in
keygen)
    key="$HOME/.winy/update-signing.key"
    [ ! -e "$key" ] || fail "$key already exists: refusing to replace a key that installed copies trust"
    mkdir -p "$(dirname "$key")"
    seed=$(openssl rand -hex 32)
    pem "$seed" "$tmp/key.pem"
    printf '%s' "$seed" > "$key"
    printf '%s\n' "$(public "$tmp/key.pem")" > update-key.pub
    echo "private key: $key (back it up offline, never commit it)"
    echo "public key: update-key.pub (commit it)"
    ;;
throwaway)
    [ -n "${GITHUB_ACTIONS:-}" ] || fail "only in GitHub Actions: it replaces update-key.pub"
    seed=$(openssl rand -hex 32)
    pem "$seed" "$tmp/key.pem"
    printf '%s\n' "$(public "$tmp/key.pem")" > update-key.pub
    printf '%s' "$seed"
    ;;
check-key)
    load_key
    echo "the signing key matches update-key.pub"
    ;;
next-version)
    cargo=$(sed -n 's/^version = "\([0-9]*\.[0-9]*\.[0-9]*\)"$/\1/p' Cargo.toml | head -n 1)
    [ -n "$cargo" ] || fail "no version in Cargo.toml"
    tag=$(git tag --list 'v*' | sed -n 's/^v\([0-9]*\.[0-9]*\.[0-9]*\)$/\1/p' | sort -V | tail -n 1)
    top=$(printf '%s\n' "$cargo" "$tag" | sort -V | tail -n 1)
    if [ -n "$tag" ] && [ "$top" != "$tag" ]; then
        echo "v$cargo"
    else
        echo "v${top%.*}.$((${top##*.} + 1))"
    fi
    ;;
source)
    good=${2:-}
    [ -n "$good" ] || { git rev-parse HEAD; exit; }
    [ "$good" != latest ] || good=$(git tag --list 'v*' --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -n 1)
    [[ $good =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "the version must look like v0.8.31"
    commit=$(git rev-parse -q --verify "refs/tags/$good^{commit}") || fail "there is no release $good"
    # an update may move files on the PC (moved.rs: the new program names). Code from before that would not find them again
    moved=src/install/moved.rs
    if git cat-file -e "HEAD:$moved" 2>/dev/null && ! git cat-file -e "$commit:$moved" 2>/dev/null; then
        for t in $(git tag --list 'v*' --sort=-v:refname); do
            if git cat-file -e "$t:$moved" 2>/dev/null; then
                fail "$good is from before the programs got their new names: updated PCs would not work with it. Pick a later one"
            fi
        done
    fi
    # it has to read what the newer version wrote down on the PCs, or an uninstall there could not give Windows its values back
    form() { local n; n=$(git show "$1:common/src/journal.rs" 2>/dev/null | sed -n 's/^pub const FORM: u32 = \([0-9]*\);.*/\1/p'); echo "${n:-1}"; }
    [ "$(form "$commit")" -ge "$(form HEAD)" ] || fail "$good cannot read the change journal of the newer version. Pick a later one"
    echo "$commit"
    ;;
sign)
    version=${2:?version} dir=${3:?folder}
    [[ $version =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version must look like v0.2.0"
    [ -s "$dir/Winy.exe" ] || fail "$dir/Winy.exe is missing"
    load_key
    sha=$(sha256sum < "$dir/Winy.exe" | cut -d ' ' -f 1)
    printf 'winy-manifest 1\nversion %s\n%s Winy.exe\n' "$version" "$sha" > "$dir/manifest.txt"
    if [ -n "${CRITICAL_MARK:-}" ]; then
        [[ $CRITICAL_MARK =~ ^winy-critical-v[0-9]+\.[0-9]+\.[0-9]+-[0-9]+h\.exe$ ]] || fail "not a critical mark: $CRITICAL_MARK"
        printf '%064d %s\n' 0 "$CRITICAL_MARK" >> "$dir/manifest.txt"
    fi
    openssl pkeyutl -sign -rawin -inkey "$tmp/key.pem" -in "$dir/manifest.txt" -out "$tmp/sig"
    openssl pkey -in "$tmp/key.pem" -pubout -out "$tmp/pub.pem"
    openssl pkeyutl -verify -rawin -pubin -inkey "$tmp/pub.pem" -in "$dir/manifest.txt" -sigfile "$tmp/sig" >&2 || fail "the new signature is not valid"
    printf '%s\n' "$(tohex < "$tmp/sig")" > "$dir/manifest.sig"
    chmod 644 "$dir/manifest.txt" "$dir/manifest.sig"
    ;;
critical)
    version=${2:?version}
    [[ $version =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version must look like v0.2.0"
    last=$(git tag --list 'v*' --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -n 1)
    if [ "${CRITICAL:-}" = true ] || { [ -n "$last" ] && git log --format=%B "$last..HEAD" | grep -qF '[critical]'; }; then
        echo "winy-critical-$version-24h.exe"
    elif [ -n "$last" ]; then
        # a release does not wait for this: without an answer the mark is missing once, and a warning says so
        if old=$(curl -sSfL --retry 2 --max-time 20 "https://github.com/${GITHUB_REPOSITORY:-n0z0/winy}/releases/download/$last/manifest.txt"); then
            grep -oE '^0{64} winy-critical-v[0-9]+\.[0-9]+\.[0-9]+-[0-9]+h\.exe$' <<< "$old" | cut -d ' ' -f 2 || true
        else
            echo "::warning title=critical mark::the manifest of $last could not be read, an earlier critical mark is not repeated" >&2
        fi
    fi
    ;;
files)
    dir=${2:?folder}
    for f in Winy.exe manifest.txt manifest.sig; do [ -s "$dir/$f" ] || fail "$dir/$f is missing"; done
    printf '%s\n' "$dir/Winy.exe" "$dir/manifest.txt" "$dir/manifest.sig"
    if [ -s "$dir/sbom.cdx.json" ]; then
        echo "$dir/sbom.cdx.json"
    else
        echo "::warning title=no list of libraries::This release goes out without sbom.cdx.json: making it failed. The program itself is complete and signed" >&2
    fi
    ;;
*) fail "usage: ci-release.sh keygen | throwaway | check-key | next-version | source [version] | critical <version> | sign <version> <dir> | files <dir>" ;;
esac
