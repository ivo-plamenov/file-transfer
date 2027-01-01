#!/usr/bin/env bash
# Reproduce the experiments on one Linux machine.
#
#   scripts/experiments.sh files     # generate the three test files (also done automatically)
#   scripts/experiments.sh tcp       # 0. TCP buffer-size sweep (plot 1 baseline)
#   scripts/experiments.sh chunk     # 1. UDP chunk-size sweep, loopback MTU 65536 and 1500
#   scripts/experiments.sh delay     # 2. inter-packet delay sweep, small and large SO_RCVBUF
#   scripts/experiments.sh loss      # 3. Go-Back-N at 0/1/5/10/20 % packet loss
#   scripts/experiments.sh corrupt   # 3b. Go-Back-N with corrupted datagrams (udp_client --corrupt-pct; no sudo)
#   scripts/experiments.sh reorder   # 4. out-of-order delivery: append vs place
#   scripts/experiments.sh all
#   scripts/experiments.sh plots     # aggregate CSVs (mean, std) and draw plots/*.png
#   scripts/experiments.sh clean     # move old results/ and plots/ aside (results.old-<time>) before a fresh run
#
# TEST FILES (scripts/make_testfiles.sh): sample.txt ~100 KB, sample.pdf ~10 MB,
# random.bin 100 MiB. Which experiment uses which file is a trade-off between evidence and
# run time (a datagram every 5 ms on the 100 MB file takes ~8.5 min PER RUN, x5 repetitions):
#
#   experiment  default files          why
#   tcp, chunk  txt, pdf, random       cheap, and all three sizes are wanted in plot 1
#   delay       pdf                    100 MB x 5 ms is hours; see DELAYS below for random.bin
#   loss        txt: 0,1,5,10,20 %     high loss on large files takes hours (every lost
#               pdf: 0,1,5 %           datagram costs a 50 ms timeout)
#   corrupt     pdf
#   reorder     pdf
#
# Override any of them from the environment, for example:
#   REPEAT=5                                     runs per configuration (assignment: >= 5)
#   CHUNK_FILES=testdata/random.bin              only the 100 MB file
#   DELAY_FILES=testdata/random.bin DELAYS=0,10us,100us   100 MB stress test, fast delays only
#   LOSS_PDF_LEVELS="0 1 5 10"  LOSS_RANDOM_LEVELS="0 1"   (the latter is slow; off by default)
#   TESTDATA=/some/dir                           where the test files live
#
# Needs sudo for `tc`, `ip` and `sysctl`. Everything it changes (netem, loopback MTU) is restored on exit.
# Results: results/*.csv, results/server_*.log, tables on stdout.
# The client exits non-zero when a transfer fails verification;
# that is expected in the blast experiments, so exit codes are deliberately ignored here.

cd "$(dirname "$0")/.." || exit 1

PORT=${PORT:-5555}
REPEAT=${REPEAT:-5}
SERVER="127.0.0.1:$PORT"
BIN=target/release
RESULTS=results
mkdir -p "$RESULTS" received

TESTDATA=${TESTDATA:-testdata}
export TESTDATA
TEXT_FILE="$TESTDATA/sample.txt"
PDF_FILE="$TESTDATA/sample.pdf"
RANDOM_FILE="$TESTDATA/random.bin"

TCP_FILES=${TCP_FILES:-"$TEXT_FILE $PDF_FILE $RANDOM_FILE"}
CHUNK_FILES=${CHUNK_FILES:-"$TEXT_FILE $PDF_FILE $RANDOM_FILE"}
DELAY_FILES=${DELAY_FILES:-"$PDF_FILE"}
DELAYS=${DELAYS:-0,10us,100us,1ms,5ms}
LOSS_TEXT_LEVELS=${LOSS_TEXT_LEVELS:-"0 1 5 10 20"}
LOSS_PDF_LEVELS=${LOSS_PDF_LEVELS:-"0 1 5"}
LOSS_RANDOM_LEVELS=${LOSS_RANDOM_LEVELS:-""}
CORRUPT_FILES=${CORRUPT_FILES:-"$PDF_FILE"}
CORRUPT_PCT=${CORRUPT_PCT:-2}
# The 100 KB file is only 98 datagrams, so one run says little about a loss rate.
LOSS_TEXT_REPEAT=${LOSS_TEXT_REPEAT:-20}
REORDER_FILE=${REORDER_FILE:-$PDF_FILE}

SERVER_PID=""

stop_server() {
    if [ -n "$SERVER_PID" ]; then
        kill "$SERVER_PID" 2>/dev/null
        wait "$SERVER_PID" 2>/dev/null
        SERVER_PID=""
    fi
}
netem_clear() { sudo tc qdisc del dev lo root 2>/dev/null; true; }
set_mtu()     { sudo ip link set dev lo mtu "$1"; }
restore_mtu() { sudo ip link set dev lo mtu 65536 2>/dev/null; true; }
cleanup()     { stop_server; netem_clear; restore_mtu; }
trap cleanup EXIT

# The kernel silently caps SO_RCVBUF at net.core.rmem_max; raise the cap so that the
# --rcvbuf values below are really granted (the server logs what it got).
raise_rmem() { sudo sysctl -q -w net.core.rmem_max=16777216; }

start_server() { # start_server tcp|udp [extra server arguments]
    local proto=$1
    shift
    stop_server
    "$BIN/${proto}_server" --port "$PORT" --out received "$@" > "$RESULTS/server_last.log" 2>&1 &
    SERVER_PID=$!
    sleep 1
}

udp_client() { "$BIN/udp_client" -s "$SERVER" -n "$REPEAT" "$@"; }
tcp_client() { "$BIN/tcp_client" -s "$SERVER" -n "$REPEAT" "$@"; }

# Keep the whole receiver log (it has the kernel's RcvbufErrors counter) and show the tail.
save_server_log() { # save_server_log <tag>
    cp "$RESULTS/server_last.log" "$RESULTS/server_$1.log" 2>/dev/null
    echo "--- receiver log (last lines; full log: $RESULTS/server_$1.log) ---"
    grep '\[udp\]' "$RESULTS/server_last.log" | tail -n 12
}

warn_old_results() { # CSVs from before the `injected_corrupt` column would be mixed with new rows
    local f
    for f in "$RESULTS"/*.csv; do
        [ -e "$f" ] || continue
        case "$f" in *_summary.csv) continue ;; esac
        if ! head -n 1 "$f" | grep -q injected_corrupt; then
            echo "WARNING: $f was written by an older client (no injected_corrupt column)."
            echo "         Run 'scripts/experiments.sh clean' first, or the CSV will mix two layouts."
        fi
    done
}

prepare() { # build and make sure the three test files exist
    warn_old_results
    cargo build --release || exit 1
    bash scripts/make_testfiles.sh || exit 1
}

exp_tcp() {
    echo; echo "######## TCP buffer-size sweep ########"
    for f in $TCP_FILES; do
        echo "== $f =="
        for b in 64 256 512 1024 1400 4096 8192 32768 65000; do
            start_server tcp -b "$b" # the same buffer size on both ends
            tcp_client -b "$b" --csv "$RESULTS/tcp.csv" --label "tcp" "$f"
        done
    done
    stop_server
}

exp_chunk() {
    local sizes=64,256,512,1024,1400,4096,8192,32768,65000
    raise_rmem
    for mtu in 65536 1500; do
        set_mtu "$mtu"
        echo; echo "######## chunk sweep, loopback MTU $mtu ########"
        start_server udp --rcvbuf 8388608
        for f in $CHUNK_FILES; do
            echo "== $f: blast (no error management): measures raw loss =="
            udp_client -m blast-place -d "${DELAY:-0}" --sweep-chunks "$sizes" \
                --csv "$RESULTS/chunk.csv" --label "mtu=$mtu blast" "$f"
            echo "== $f: go-back-N (reliable): retransmissions show the cost of loss =="
            udp_client -m gbn -w 16 -t 100 --sweep-chunks "$sizes" \
                --csv "$RESULTS/chunk.csv" --label "mtu=$mtu gbn" "$f"
        done
        save_server_log "chunk_mtu$mtu"
        stop_server
    done
    restore_mtu
}

exp_delay() {
    raise_rmem
    for rb in 4096 8388608; do
        echo; echo "######## delay sweep, requested SO_RCVBUF $rb ########"
        start_server udp --rcvbuf "$rb"
        for f in $DELAY_FILES; do
            echo "== $f =="
            udp_client -m blast-place -b 1024 --sweep-delays "$DELAYS" \
                --csv "$RESULTS/delay.csv" --label "rcvbuf=$rb" "$f"
        done
        save_server_log "delay_rcvbuf$rb"
        stop_server
    done
}

loss_phase() { # loss_phase <file> "<levels>" [runs]
    local f=$1 levels=$2 runs=${3:-$REPEAT} loss
    [ -n "$levels" ] || return 0
    for loss in $levels; do
        netem_clear
        if [ "$loss" -gt 0 ]; then sudo tc qdisc add dev lo root netem loss "${loss}%"; fi
        echo "--- $f: loss ${loss}% ---"
        udp_client -n "$runs" -m gbn -w 8 -b 1024 -t 50 -r 20 \
            --csv "$RESULTS/loss.csv" --label "loss=${loss}%" "$f"
    done
    netem_clear
}

exp_loss() {
    start_server udp
    echo; echo "######## Go-Back-N under packet loss (netem loss applies to data AND ACKs) ########"
    loss_phase "$TEXT_FILE"   "$LOSS_TEXT_LEVELS" "$LOSS_TEXT_REPEAT"
    loss_phase "$PDF_FILE"    "$LOSS_PDF_LEVELS"
    loss_phase "$RANDOM_FILE" "$LOSS_RANDOM_LEVELS"
    save_server_log loss
    stop_server
}

exp_corrupt() {
    # Software fault injection: the CLIENT flips one bit in CORRUPT_PCT % of its Data
    # datagrams after the CRC is computed. (`tc netem corrupt` is not used: the kernel can
    # drop a damaged datagram before it reaches our CRC check, which would show corrupt=0.)
    start_server udp
    echo; echo "######## Go-Back-N with ${CORRUPT_PCT}% corrupted datagrams (udp_client --corrupt-pct) ########"
    netem_clear
    for f in $CORRUPT_FILES; do
        udp_client -m gbn -w 8 -b 1024 -t 50 -r 20 --corrupt-pct "$CORRUPT_PCT" \
            --csv "$RESULTS/corrupt.csv" --label "corrupt=${CORRUPT_PCT}%" "$f"
    done
    save_server_log corrupt
    stop_server
}

exp_reorder() {
    local f=$REORDER_FILE name
    name=$(basename "$f")
    raise_rmem
    echo; echo "######## out-of-order delivery (netem delay + reorder), file $f ########"
    netem_clear
    sudo tc qdisc add dev lo root netem limit 100000 delay 10ms reorder 25% 50%
    for mode in blast-append blast-place; do
        start_server udp --rcvbuf 8388608 --trace-order
        echo "--- mode $mode ---"
        udp_client -m "$mode" -b 1024 -d 50us \
            --csv "$RESULTS/reorder.csv" --label "reorder $mode" "$f"
        save_server_log "reorder_$mode"
        cp "received/received_$name.arrival.txt" "$RESULTS/arrival_$mode.txt" 2>/dev/null
        sha256sum "$f" "received/received_$name"
        stop_server
    done
    netem_clear
}

case "${1:-}" in
    files)   bash scripts/make_testfiles.sh ;;
    tcp)     prepare && exp_tcp ;;
    clean)   t=$(date +%Y%m%d-%H%M%S); mkdir -p "results.old-$t" && mv "$RESULTS"/* "results.old-$t"/ 2>/dev/null; \
             [ -d plots ] && mv plots "plots.old-$t"; echo "old data moved to results.old-$t" ;;
    plots)   python3 scripts/aggregate.py "$RESULTS"/*.csv 2>/dev/null; python3 scripts/make_plots.py --results "$RESULTS" --out plots ;;
    chunk)   prepare && exp_chunk ;;
    delay)   prepare && exp_delay ;;
    loss)    prepare && exp_loss ;;
    corrupt) prepare && exp_corrupt ;;
    reorder) prepare && exp_reorder ;;
    all)     prepare && exp_tcp && exp_chunk && exp_delay && exp_loss && exp_corrupt && exp_reorder ;;
    *)       sed -n '2,12p' "$0"; exit 2 ;;
esac
