#!/usr/bin/env bash
# Generate the three test files used for the test file transfers:
#   scripts/make_testfiles.sh            create the files that are missing
#   scripts/make_testfiles.sh --force    recreate all of them
#
#   sample.txt   about 100 KB  numbered text lines: easy to diff by eye (sanity check)
#   sample.pdf   about  10 MB  a valid PDF page with a large embedded image (typical transfer)
#   random.bin   100 MiB       head -c 100M /dev/urandom (stress test: loss, buffer effects)
#
# sample.txt and sample.pdf are deterministic (same bytes on every machine); random.bin is not.
set -euo pipefail
cd "$(dirname "$0")/.."

DIR=${TESTDATA:-testdata}
FORCE=0
[ "${1:-}" = "--force" ] && FORCE=1
mkdir -p "$DIR"

need() { [ "$FORCE" = 1 ] || [ ! -s "$1" ]; }

if need "$DIR/sample.txt"; then
    seq -f 'Line %06.0f: The quick brown fox jumps over the lazy dog, again and again.' 1 1334 \
        > "$DIR/sample.txt"
fi

if need "$DIR/sample.pdf"; then
    python3 - "$DIR/sample.pdf" <<'PY'
import random, sys

W = H = 1826  # 1826 * 1826 * 3 bytes of raw RGB = 10.0 MB
image = random.Random(42).randbytes(W * H * 3)  # fixed seed: identical file everywhere
page = (b"q 500 0 0 500 47 200 cm /Im0 Do Q\n"
        b"BT /F1 16 Tf 47 780 Td (TCP vs UDP file transfer - 10 MB test PDF) Tj ET\n")

objects = [
    b"<< /Type /Catalog /Pages 2 0 R >>",
    b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R "
    b"/Resources << /XObject << /Im0 5 0 R >> /Font << /F1 6 0 R >> >> >>",
    b"<< /Length %d >>\nstream\n" % len(page) + page + b"endstream",
    b"<< /Type /XObject /Subtype /Image /Width %d /Height %d /ColorSpace /DeviceRGB "
    b"/BitsPerComponent 8 /Length %d >>\nstream\n" % (W, H, len(image)) + image + b"\nendstream",
    b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
]

out = bytearray(b"%PDF-1.4\n")
offsets = []
for i, body in enumerate(objects, start=1):
    offsets.append(len(out))
    out += b"%d 0 obj\n" % i + body + b"\nendobj\n"
xref = len(out)
out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
for off in offsets:
    out += b"%010d 00000 n \n" % off
out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objects) + 1, xref)
open(sys.argv[1], "wb").write(out)
PY
fi

if need "$DIR/random.bin"; then
    head -c 100M /dev/urandom > "$DIR/random.bin"
fi

for f in sample.txt sample.pdf random.bin; do
    printf '%-12s %12s bytes  sha256 %s\n' "$f" "$(stat -c %s "$DIR/$f")" "$(sha256sum "$DIR/$f" | cut -c1-16)"
done
