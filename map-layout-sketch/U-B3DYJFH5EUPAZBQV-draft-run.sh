#!/bin/sh
# Every check of the fifth round for one seed: run.sh <binary> <seed> <folder>
S=$1
$S checks "$2" 8 new > "$3/$2.txt" 2>&1
$S checks2 "$2" 8 new >> "$3/$2.txt" 2>&1
$S lone "$2" new >> "$3/$2.txt" 2>&1
$S bores "$2" new 8 >> "$3/$2.txt" 2>&1
$S why "$2" new >> "$3/$2.txt" 2>&1
echo complete >> "$3/$2.txt"
