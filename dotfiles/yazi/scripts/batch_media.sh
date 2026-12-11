#!/usr/bin/env bash
# Batch image, PDF, and video compress/convert helper for Yazi (c i / c p / c v).
set -euo pipefail

mode="${1:-}"
shift || true

if [ -z "$mode" ] || [ "$#" -eq 0 ]; then
    exit 0
fi

notify_msg() {
    local title="$1"
    local body="$2"
    if command -v notify-send >/dev/null 2>&1; then
        notify-send -a "Yazi" "$title" "$body" >/dev/null 2>&1 || true
    fi
}

human_size() {
    local bytes="$1"
    awk -v b="$bytes" 'BEGIN {
        if (b >= 1048576) printf "%.1f MB", b/1048576;
        else if (b >= 1024) printf "%.0f KB", b/1024;
        else printf "%d B", b;
    }'
}

unique_out() {
    local dir="$1"
    local stem="$2"
    local ext="$3"
    local candidate="$dir/${stem}.${ext}"
    local n=1
    while [ -e "$candidate" ]; do
        candidate="$dir/${stem}_${n}.${ext}"
        n=$((n + 1))
    done
    printf '%s' "$candidate"
}

case "$mode" in
    image)
        if ! command -v magick >/dev/null 2>&1; then
            echo "Error: ImageMagick (magick) is not installed."
            read -r -n 1 -p "Press any key..."
            exit 1
        fi
        choice=$(printf '%s\n' \
            "1) Compress (keep format, 82% quality)" \
            "2) Convert to WebP (85% quality - smallest)" \
            "3) Convert to JPEG (88% quality)" \
            "4) Convert to PNG (lossless)" \
            "5) Resize max 1920px & compress (82%)" \
            | fzf --prompt="Image Batch > " --height=45% --layout=reverse --border=rounded --header="Process $# file(s)") || exit 0

        count=0
        before_total=0
        after_total=0
        for f in "$@"; do
            [ -f "$f" ] || continue
            dir=$(dirname "$f")
            base=$(basename "$f")
            stem="${base%.*}"
            ext="${base##*.}"
            [ "$stem" = "$base" ] && ext="png"
            b_size=$(stat -c%s "$f")
            before_total=$((before_total + b_size))

            case "$choice" in
                1*)
                    out=$(unique_out "$dir" "${stem}-compressed" "$ext")
                    magick "$f" -strip -quality 82 "$out"
                    ;;
                2*)
                    out=$(unique_out "$dir" "$stem" "webp")
                    magick "$f" -strip -quality 85 "$out"
                    ;;
                3*)
                    out=$(unique_out "$dir" "$stem" "jpg")
                    magick "$f" -strip -quality 88 "$out"
                    ;;
                4*)
                    out=$(unique_out "$dir" "$stem" "png")
                    magick "$f" -strip "$out"
                    ;;
                5*)
                    out=$(unique_out "$dir" "${stem}-1920" "$ext")
                    magick "$f" -resize '1920x1920>' -strip -quality 82 "$out"
                    ;;
            esac
            a_size=$(stat -c%s "$out")
            after_total=$((after_total + a_size))
            count=$((count + 1))
        done
        if [ "$count" -gt 0 ]; then
            notify_msg "Image Batch Complete" "$count file(s): $(human_size "$before_total") -> $(human_size "$after_total")"
        fi
        ;;

    pdf)
        if ! command -v gs >/dev/null 2>&1; then
            echo "Error: Ghostscript (gs) is not installed."
            read -r -n 1 -p "Press any key..."
            exit 1
        fi
        choice=$(printf '%s\n' \
            "1) Balanced (/ebook - 150 DPI, Recommended)" \
            "2) Smallest (/screen - 72 DPI, email/chat)" \
            "3) High Quality (/printer - 300 DPI)" \
            | fzf --prompt="PDF Compress > " --height=40% --layout=reverse --border=rounded --header="Compress $# PDF file(s)") || exit 0

        preset="/ebook"
        case "$choice" in
            2*) preset="/screen" ;;
            3*) preset="/printer" ;;
        esac

        count=0
        before_total=0
        after_total=0
        for f in "$@"; do
            [ -f "$f" ] || continue
            dir=$(dirname "$f")
            base=$(basename "$f")
            stem="${base%.*}"
            out=$(unique_out "$dir" "${stem}-compressed" "pdf")
            b_size=$(stat -c%s "$f")
            before_total=$((before_total + b_size))

            gs -sDEVICE=pdfwrite -dCompatibilityLevel=1.4 -dPDFSETTINGS="$preset" \
                -dNOPAUSE -dQUIET -dBATCH -sOutputFile="$out" "$f"

            a_size=$(stat -c%s "$out")
            after_total=$((after_total + a_size))
            count=$((count + 1))
        done
        if [ "$count" -gt 0 ]; then
            notify_msg "PDF Compressed ($preset)" "$count file(s): $(human_size "$before_total") -> $(human_size "$after_total")"
        fi
        ;;

    video)
        if ! command -v ffmpeg >/dev/null 2>&1; then
            echo "Error: ffmpeg is not installed."
            read -r -n 1 -p "Press any key..."
            exit 1
        fi
        count=0
        before_total=0
        after_total=0
        for f in "$@"; do
            [ -f "$f" ] || continue
            dir=$(dirname "$f")
            base=$(basename "$f")
            stem="${base%.*}"
            out=$(unique_out "$dir" "${stem}-compressed" "mp4")
            b_size=$(stat -c%s "$f")
            before_total=$((before_total + b_size))

            ffmpeg -hide_banner -loglevel warning -stats -i "$f" \
                -c:v libx264 -crf 24 -preset medium -c:a aac -b:a 128k -movflags +faststart "$out"

            a_size=$(stat -c%s "$out")
            after_total=$((after_total + a_size))
            count=$((count + 1))
        done
        if [ "$count" -gt 0 ]; then
            notify_msg "Video Compressed" "$count file(s): $(human_size "$before_total") -> $(human_size "$after_total")"
        fi
        ;;
esac
