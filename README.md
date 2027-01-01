# file-transfer

Sends files over TCP and over UDP (Go-Back-N, or without error management) and verifies them.

## Build and test

    cargo build --release
    cargo test
    bash scripts/make_testfiles.sh     # testdata/: sample.txt, sample.pdf, random.bin

## Run a transfer

TCP, in two terminals:

    target/release/tcp_server -p 5555 -o received -b 65536
    target/release/tcp_client -s 127.0.0.1:5555 -b 65536 testdata/sample.pdf

UDP, in two terminals:

    target/release/udp_server -p 5555 -o received
    target/release/udp_client -s 127.0.0.1:5555 -m gbn -b 1024 -w 8 testdata/sample.pdf

`-m blast-append` and `-m blast-place` turn error management off; `blast-place` also
handles reordering. Every program lists its options with `--help`.

Finished files appear as `received/received_<name>`. While a transfer runs the data is in a
`.part` file, which is deleted if the transfer fails.

## Reproduce the plots

Linux only; needs `sudo` (for `tc`, `ip`, `sysctl`), Python 3 and matplotlib.

    bash scripts/experiments.sh clean      # set old results and plots aside

| Plot | Run first |
|---|---|
| `plot1_throughput_vs_chunk.png` | `bash scripts/experiments.sh tcp` and `... chunk` |
| `plot2_loss_vs_delay.png` | `bash scripts/experiments.sh delay` |
| `plot3_goodput_retransmissions_vs_loss.png` | `bash scripts/experiments.sh loss` |
| `plot4_arrival_order.png` | `bash scripts/experiments.sh reorder` |

Then `bash scripts/experiments.sh plots`. `... all` runs every experiment, and
`... corrupt` checks Go-Back-N against damaged datagrams. Raw results are in `results/*.csv`.

## Timing columns

`send_secs` is the time until the receiver has the data (TCP: its `RECEIVED` line; UDP
Go-Back-N: the last ACK). For the blast modes it is only the time to send. `total_secs`
also includes the handshake and the receiver's hash check.
