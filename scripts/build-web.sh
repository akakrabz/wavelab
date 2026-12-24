#!/usr/bin/env sh
# Build the static web bundle.
set -eu
target=wasm32-unknown-unknown
[ -d "$(rustc --print target-libdir --target $target)" ] || rustup target add $target
command -v trunk >/dev/null 2>&1 || cargo install --locked trunk
cd "$(dirname "$0")/../crates/wavelab"
trunk build --release "$@"
# compressed copies for nginx's `gzip_static`
for f in dist/*.wasm dist/*.js; do
  gzip -9 -k -f "$f"
  if command -v brotli >/dev/null 2>&1; then brotli -q 11 -k -f "$f"; fi
done
ls -l dist
echo "Bundle: crates/wavelab/dist (serve it as static files)"
