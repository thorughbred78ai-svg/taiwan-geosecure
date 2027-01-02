#!/usr/bin/env bash
# Fetch COCO-only Apache-2.0 vision weights (not bundled in repo) and
# verify pinned SHA-256. Usage: fetch_vision_models.sh [model-dir]
set -euo pipefail
DIR="${1:-$HOME/.local/share/geosecure-vision/models}"
mkdir -p "$DIR"
fetch() { # file url sha256
  if [ -f "$DIR/$1" ] && echo "$3  $DIR/$1" | sha256sum -c - >/dev/null 2>&1; then
    echo "ok (cached) $1"; return
  fi
  timeout 600 curl -L --fail --retry 3 -o "$DIR/$1.tmp" "$2"
  echo "$3  $DIR/$1.tmp" | sha256sum -c -
  mv "$DIR/$1.tmp" "$DIR/$1"
  echo "ok $1"
}
fetch dfine-nano-coco.onnx \
  https://huggingface.co/onnx-community/dfine-nano-coco-ONNX/resolve/main/onnx/model.onnx \
  f7febe9695cd6f71120abbeb0642d3d6b6c6bcc36f0ba1d79b66d302b5860814
fetch rtdetrv2-r18vd-coco.onnx \
  https://huggingface.co/onnx-community/rtdetr_v2_r18vd-ONNX/resolve/main/onnx/model.onnx \
  583a236ac21c95a7fd94f284fc21485e42355bfef82c27011ba78fbc09ee87e2
echo "models in $DIR"
