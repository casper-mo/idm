#!/usr/bin/env bash
# Stand-in for yt-dlp used by the integration tests (src/integration_tests.rs).
# It answers the same command lines the app sends and prints the same
# IDMT / IDMK / IDMP / IDMF lines, so the real scheduler can be exercised
# without the network. Behaviour is picked by words in the URL:
#   list=BROKEN  playlist that doesn't exist (falls back with --no-playlist)
#   list=...     a 2-video playlist
#   slow         downloads take ~5 s (to test pause/cancel)
#   netfail      fails with a network error
#   loginfail    fails asking for cookies

args="$*"
url="${@: -1}"

if [[ "$args" == *"--version"* ]]; then echo "2026.12.06"; exit 0; fi

if [[ "$args" == *"--flat-playlist"* ]]; then
  if [[ "$url" == *"list=BROKEN"* && "$args" != *"--no-playlist"* ]]; then
    echo "ERROR: [youtube:tab] BROKEN: The playlist does not exist." >&2; exit 1
  fi
  if [[ "$url" == *"list="* && "$args" != *"--no-playlist"* ]]; then
    echo '{"_type":"playlist","title":"Test: List","extractor_key":"YoutubeTab","entries":[{"_type":"url","ie_key":"Youtube","id":"aaa","url":"https://www.youtube.com/watch?v=aaa","title":"One","duration":61},{"_type":"url","ie_key":"Youtube","id":"bbb","url":"https://www.youtube.com/watch?v=bbb","title":"Two"}]}'
    exit 0
  fi
  echo '{"id":"vid1","title":"Single video","extractor_key":"Youtube","webpage_url":"https://www.youtube.com/watch?v=vid1","duration":10}'
  exit 0
fi

if [[ "$url" == *netfail* ]]; then echo "ERROR: Unable to download webpage: The read operation timed out" >&2; exit 1; fi
if [[ "$url" == *loginfail* ]]; then echo "ERROR: [instagram] x: login required. Use --cookies" >&2; exit 1; fi

outdir=""; tmpl=""; prev=""
for a in "$@"; do
  [[ "$prev" == "-P" ]] && outdir="$a"
  [[ "$prev" == "-o" ]] && tmpl="$a"
  prev="$a"
done
id="${url##*v=}"; id="${id%%&*}"
name=$(printf '%s' "$tmpl" | sed -e "s/%(title)s/Title $id/" -e "s/%(id)s/$id/" -e "s/%(ext)s/mp4/")
file="$outdir/$name"

echo "IDMTTitle $id"
echo "IDMK$id|137+140"
delay=0.02; [[ "$url" == *slow* ]] && delay=0.5
for part in 1 2; do
  for i in 1 2 3 4 5; do
    echo "IDMP{\"status\": \"downloading\", \"downloaded_bytes\": $((i * 20)), \"total_bytes\": 100, \"tmpfilename\": \"$file.f$part.part\"}"
    sleep "$delay"
  done
  echo "IDMP{\"status\": \"finished\", \"downloaded_bytes\": 100, \"total_bytes\": 100}"
done
echo "[Merger] Merging formats into \"$file\""
mkdir -p "$outdir" && touch "$file"
echo "IDMF$file"
