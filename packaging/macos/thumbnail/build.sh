#!/bin/bash
set -eu
here=$(dirname "$0")
out="$1/Contents"
mkdir -p "$out/MacOS"
swiftc -O -target "$2-apple-macosx12.0" -application-extension -parse-as-library -emit-executable \
 -Xlinker -e -Xlinker _NSExtensionMain -import-objc-header "$here/archive.h" -larchive \
 "$here/Thumbnail.swift" -o "$out/MacOS/FigThumbnail"
sed "s/@VERSION@/$3/g" "$here/Info.plist.in" > "$out/Info.plist"
plutil -lint "$out/Info.plist"
