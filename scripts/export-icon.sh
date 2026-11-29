#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
ffmpeg -hide_banner -loglevel error -i assets/moru.svg -frames:v 1 -y assets/moru-source.png
ffmpeg -hide_banner -loglevel error -i assets/moru.svg -vf scale=256:256:flags=lanczos -frames:v 1 -y assets/moru.png
ffmpeg -hide_banner -loglevel error -i assets/moru.svg -vf scale=64:64:flags=lanczos -f rawvideo -pix_fmt rgba -frames:v 1 -y assets/moru-64.rgba
