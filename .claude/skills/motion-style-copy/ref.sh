#!/usr/bin/env bash
# Frame tools for studying a reference video's motion graphics (free, local ffmpeg).
#   ref.sh overview <video> <outdir> [every_s=6]        contact sheets, one frame every N s, time-stamped mm:ss
#   ref.sh cuts     <video> [threshold=0.3]             scene-cut times in seconds
#   ref.sh zoom     <video> <outdir> <start_s> <len_s> [fps=4]   one sheet of a short range, stamped in centiseconds
#   ref.sh full     <video> <outdir> <t_s>...           full-size PNGs at those times (for reading type and shapes)
#   ref.sh sample   <png> <x:y>...                       RGB of single pixels (measure colours)
set -euo pipefail
FONT="fontfile='C\:/Windows/Fonts/arialbd.ttf'"
cmd=${1:-}; shift || true
case "$cmd" in
  overview)
    v=$1; o=$2; n=${3:-6}; mkdir -p "$o"
    ffprobe -v error -show_entries format=duration:stream=width,height -of compact "$v"
    ffmpeg -hide_banner -loglevel error -y -i "$v" -vf "fps=1/$n,scale=320:-2,drawtext=$FONT:text='%{pts\:gmtime\:0\:%M\\\\\:%S}':x=4:y=4:fontsize=18:fontcolor=yellow:box=1:boxcolor=black,tile=6x6:padding=3" "$o/overview-%02d.jpg"
    ls "$o"/overview-*.jpg ;;
  cuts)
    v=$1; th=${2:-0.3}
    ffmpeg -hide_banner -i "$v" -vf "select='gt(scene,$th)',showinfo" -an -f null - 2>&1 | grep -oE "pts_time:[0-9.]+" | cut -d: -f2 | awk '{printf "%.1f ", $1} END {print ""}' ;;
  zoom)
    v=$1; o=$2; s=$3; l=$4; f=${5:-4}; mkdir -p "$o"
    rows=$(( (l * f + 5) / 6 ))
    ffmpeg -hide_banner -loglevel error -y -ss "$s" -t "$l" -i "$v" -vf "fps=$f,scale=400:-2,drawtext=$FONT:text='%{eif\:(t+$s)*100\:d}':x=4:y=4:fontsize=16:fontcolor=yellow:box=1:boxcolor=black,tile=6x$rows:padding=3" -frames:v 1 "$o/zoom-$s.jpg"
    echo "$o/zoom-$s.jpg (labels are centiseconds: 2657 = 26.57 s)" ;;
  full)
    v=$1; o=$2; shift 2; mkdir -p "$o"
    for t in "$@"; do ffmpeg -hide_banner -loglevel error -y -ss "$t" -i "$v" -frames:v 1 "$o/full-$t.png"; echo "$o/full-$t.png"; done ;;
  sample)
    p=$1; shift
    for xy in "$@"; do printf "%s " "$xy"; ffmpeg -hide_banner -loglevel error -i "$p" -vf "crop=1:1:${xy%%:*}:${xy##*:},format=rgb24" -f rawvideo - | od -An -tu1 | tr -s ' '; done ;;
  *) sed -n '2,8p' "$0"; exit 1 ;;
esac
