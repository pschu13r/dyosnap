#!/bin/bash
# Builds the signed apt and dnf repositories that GitHub Pages serves.
#   scripts/update-repo.sh <packages dir> <output dir>
#
# <packages dir> holds the .deb and .rpm files (any depth). <output dir> is replaced
# with the finished site: apt/, rpm/, the public key, the setup files and index.html.
#
# The GPG signing key must already be imported. Set REPO_GPG_KEY_ID to pick a key;
# otherwise the one secret key in the keyring is used.
# Needs apt-utils (apt-ftparchive), rpm (rpmsign), createrepo-c (also modifyrepo_c), gnupg,
# appstream (appstreamcli) and librsvg2-bin (rsvg-convert). It runs no project code; the
# AppStream data comes from the files in linux/.
set -euo pipefail

[ $# -eq 2 ] || { echo "usage: $0 <packages dir> <output dir>"; exit 1; }
SRC=$(cd "$1" && pwd)
OUT=$2
ROOT=$(cd "$(dirname "$0")/.." && pwd)
URL="https://dyosnap.github.io"

for tool in apt-ftparchive rpmsign createrepo_c modifyrepo_c gpg gzip tar python3 appstreamcli rsvg-convert; do
    command -v "$tool" > /dev/null || { echo "$tool is missing"; exit 1; }
done

if [ -z "${REPO_GPG_KEY_ID:-}" ]; then
    REPO_GPG_KEY_ID=$(gpg --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')
fi
[ -n "$REPO_GPG_KEY_ID" ] || { echo "No GPG secret key found"; exit 1; }
echo "==> Signing with key $REPO_GPG_KEY_ID"

rm -rf "$OUT"
mkdir -p "$OUT/apt/pool/main/d/dyosnap" "$OUT/rpm"
OUT=$(cd "$OUT" && pwd)

find "$SRC" -name '*.deb' -exec cp {} "$OUT/apt/pool/main/d/dyosnap/" \;
find "$SRC" -name '*.rpm' -exec cp {} "$OUT/rpm/" \;

echo "==> AppStream catalog"
# GNOME Software and KDE Discover search these catalogs. They are built from the files in
# linux/ (not from the packages), so a repo-only run can publish them without a release.
APP_ID=io.github.pschu13r.DyoSnap
CAT=$(mktemp -d)
trap 'rm -rf "$CAT"' EXIT
for size in 48 64 128; do
    mkdir -p "$CAT/${size}x${size}"
    rsvg-convert -w "$size" -h "$size" "$ROOT/linux/$APP_ID.svg" -o "$CAT/${size}x${size}/$APP_ID.png"
done
python3 - "$ROOT/linux" "$APP_ID" "$CAT/appstream.xml" <<'PY'
import sys
import xml.etree.ElementTree as ET

linux, app_id, out = sys.argv[1:]

def desktop_list(key):
    for line in open(f"{linux}/{app_id}.desktop", encoding="utf-8"):
        if line.startswith(key + "="):
            return [v for v in line.split("=", 1)[1].strip().split(";") if v]
    return []

component = ET.parse(f"{linux}/{app_id}.metainfo.xml").getroot()

# The metainfo is indented for reading. Keep that whitespace out of the descriptions.
for el in component.find("description").iter():
    el.text = " ".join(el.text.split()) if el.text and el.text.strip() else None
    el.tail = " ".join(el.tail.split()) if el.tail and el.tail.strip() else None

extra = ET.Element("extra")
ET.SubElement(extra, "pkgname").text = "dyosnap"
for group_tag, item_tag, key in (("categories", "category", "Categories"), ("keywords", "keyword", "Keywords")):
    group = ET.SubElement(extra, group_tag)
    for value in desktop_list(key):
        ET.SubElement(group, item_tag).text = value
ET.SubElement(extra, "icon", type="stock").text = app_id
for size in ("48", "64", "128"):
    ET.SubElement(extra, "icon", type="cached", width=size, height=size).text = f"{app_id}.png"

# Put the new elements right after <id>.
position = list(component).index(component.find("id")) + 1
for offset, el in enumerate(extra):
    component.insert(position + offset, el)

root = ET.Element("components", origin="dyosnap", version="1.0")
root.append(component)
ET.indent(root)
ET.ElementTree(root).write(out, encoding="utf-8", xml_declaration=True)
PY
# A real error fails the build; pedantic notes do not.
appstreamcli validate --no-net "$CAT/appstream.xml"
appstreamcli convert "$CAT/appstream.xml" "$CAT/Components.yml"

# Same bytes on every run, so the files only change when the app data does.
pack() { # <tar file> <folder> <paths...>
    local tarfile=$1 folder=$2; shift 2
    tar --sort=name --mtime='2000-01-01 UTC' --owner=0 --group=0 --numeric-owner \
        -cf "$tarfile" -C "$folder" "$@"
    gzip -9kn "$tarfile"
}

echo "==> apt repository"
cd "$OUT/apt"
for arch in amd64 arm64; do
    dir="dists/stable/main/binary-$arch"
    mkdir -p "$dir"
    apt-ftparchive --arch "$arch" packages pool > "$dir/Packages"
    gzip -9kn "$dir/Packages"
done
# DEP-11 is apt's AppStream format. apt only fetches files that Release hashes, and it
# wants the uncompressed files hashed too, so keep both. Icons sit at the tar root. Which
# icon sizes a client fetches is its own apt setting (apt-config-icons: 48 and 64 px).
dep11=dists/stable/main/dep11
mkdir -p "$dep11"
for arch in amd64 arm64; do
    cp "$CAT/Components.yml" "$dep11/Components-$arch.yml"
    gzip -9kn "$dep11/Components-$arch.yml"
done
for size in 48x48 64x64 128x128; do
    pack "$dep11/icons-$size.tar" "$CAT/$size" "$APP_ID.png"
done
# By-hash: new index files get new URLs, so apt never mixes a fresh Release with an index
# that GitHub Pages still has cached (up to 10 minutes).
apt-ftparchive \
    -o APT::FTPArchive::DoByHash=true \
    -o APT::FTPArchive::Release::Origin=DyoSnap \
    -o APT::FTPArchive::Release::Label=DyoSnap \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Architectures="amd64 arm64" \
    release dists/stable > dists/stable/Release
gpg --batch --yes --local-user "$REPO_GPG_KEY_ID" --clearsign \
    -o dists/stable/InRelease dists/stable/Release
gpg --batch --yes --local-user "$REPO_GPG_KEY_ID" --armor --detach-sign \
    -o dists/stable/Release.gpg dists/stable/Release

echo "==> dnf repository"
cd "$OUT/rpm"
for rpm in *.rpm; do
    [ -e "$rpm" ] || break
    # Replace any old signature, so a package is never signed twice.
    rpmsign --delsign "$rpm" > /dev/null
    rpmsign --addsign --define "_gpg_name $REPO_GPG_KEY_ID" "$rpm" > /dev/null
done
createrepo_c --quiet .
# gz on purpose: dnf did not unpack the icons from the default zstd tarball.
pack "$CAT/appstream-icons.tar" "$CAT" 48x48 64x64 128x128
gzip -9n -c "$CAT/appstream.xml" > "$CAT/appstream.xml.gz"
modifyrepo_c --compress-type gz --mdtype=appstream "$CAT/appstream.xml.gz" repodata/ > /dev/null
modifyrepo_c --compress-type gz --mdtype=appstream-icons "$CAT/appstream-icons.tar.gz" repodata/ > /dev/null
gpg --batch --yes --local-user "$REPO_GPG_KEY_ID" --armor --detach-sign \
    -o repodata/repomd.xml.asc repodata/repomd.xml

echo "==> Site files"
cd "$OUT"
touch .nojekyll
gpg --export --armor "$REPO_GPG_KEY_ID" > dyosnap-archive-keyring.asc
cp "$ROOT/linux/dyosnap.sources" dyosnap.sources
# The package finds the key in a file; a download from the site fetches it by URL.
sed "s|^gpgkey=.*|gpgkey=$URL/dyosnap-archive-keyring.asc|" "$ROOT/linux/dyosnap.repo" > dyosnap.repo
cat > index.html <<HTML
<!doctype html>
<meta charset="utf-8">
<title>DyoSnap packages</title>
<h1>DyoSnap packages</h1>
<p>Signed apt and dnf repositories for <a href="https://github.com/pschu13r/dyosnap">DyoSnap</a>.
Installing the .deb or .rpm from GitHub sets this up for you. To add it by hand:</p>
<h2>Ubuntu, Debian</h2>
<pre>sudo curl -fsSL $URL/dyosnap-archive-keyring.asc -o /usr/share/keyrings/dyosnap-archive-keyring.asc
sudo curl -fsSL $URL/dyosnap.sources -o /etc/apt/sources.list.d/dyosnap.sources
sudo apt update &amp;&amp; sudo apt install dyosnap</pre>
<h2>Fedora</h2>
<pre>sudo dnf config-manager addrepo --from-repofile=$URL/dyosnap.repo
sudo dnf install dyosnap</pre>
HTML
echo "==> Wrote $OUT"
