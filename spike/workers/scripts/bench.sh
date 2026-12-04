#!/bin/sh
# Builds the plain variant and measures the pattern's costs; every line is key=value, so
# `bench.sh > run.txt` is the record. `bench.sh quick` shortens every run.
#   memory       what the slots take, at two interest-volume sizes
#   throughput   over 1 to 8 workers, in layers so each cost is attributable: the pattern alone
#                (a fixed block, an unread payload), then the synthetic generator, then the
#                client reading the bytes, then compute standing in for worldgen and meshing
#   latency      request to ready at low load, with the pump spinning and at frame pace
#   cancel       a disconnect and a single slot cancelled in the middle of a write
set -eu
. "$(dirname "$0")/env.sh"
"$(dirname "$0")/build.sh" linux > /dev/null
bench=$out/linux/bench
secs=3
trials=40
[ "${1:-}" = quick ] && { secs=1; trials=10; }

echo "# host: $(uname -srm), $(nproc) threads, $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2 | sed 's/^ //')"
echo "# load: $(cut -d' ' -f1-3 /proc/loadavg)"

echo "## memory"
"$bench" memory workers=4 chunks=4096 meshes=256
"$bench" memory workers=4 chunks=1024 meshes=64
"$bench" memory workers=4 chunks=1024 meshes=64 thp=1

echo "## pattern overhead alone: workers write a fixed block, the client never reads it"
for workers in 1 2 4 8; do
    "$bench" run workers=$workers chunks=256 meshes=256 work=0 constant=1 touch=0 secs=$secs
done

echo "## and with the synthetic generator and digest, the client still not reading"
for workers in 1 2 4 8; do
    "$bench" run workers=$workers chunks=256 meshes=256 work=0 constant=0 touch=0 secs=$secs
done

echo "## and with the client reading every byte"
for workers in 1 2 4 8; do
    "$bench" run workers=$workers chunks=256 meshes=256 work=0 constant=0 touch=1 secs=$secs
done

echo "## throughput, compute per 512-byte block standing in for worldgen and meshing"
for workers in 1 2 4 8; do
    "$bench" run workers=$workers chunks=256 meshes=256 work=4000 touch=1 secs=$secs
done

echo "## latency at low load"
"$bench" run workers=4 chunks=64 meshes=64 work=4000 secs=$secs inflight=1 pump_us=0
"$bench" run workers=4 chunks=64 meshes=64 work=4000 secs=$secs inflight=4 pump_us=0
"$bench" run workers=4 chunks=64 meshes=64 work=4000 secs=$secs inflight=4 pump_us=2000
"$bench" run workers=4 chunks=64 meshes=64 work=4000 secs=$secs inflight=32 pump_us=16000

echo "## cancellation"
"$bench" cancel workers=4 slots=256 work=20000 trials=$trials
"$bench" cancel workers=4 slots=256 work=100000 trials=$trials
"$bench" cancel workers=8 slots=256 work=20000 trials=$trials
