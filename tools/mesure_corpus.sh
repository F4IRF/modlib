#!/usr/bin/env bash
# Count how many decoders mention each signal processing block. The input
# directory contains one subdirectory per decoder or mode. Keyword matches
# provide an approximate usage ranking.
#
# Usage: tools/mesure_corpus.sh [--list] <corpus-directory>
#   --list prints the matching subdirectories for each block as Markdown.
#   --liste remains available for compatibility.
set -euo pipefail
LIST_MATCHES=0
if [[ "${1:-}" == "--list" || "${1:-}" == "--liste" ]]; then LIST_MATCHES=1; shift; fi
if [[ $# -ne 1 || ! -d "$1" ]]; then
  echo "Usage: $0 [--list] <corpus-directory>" >&2
  exit 2
fi
cd "$1"

total=$(find . -mindepth 1 -maxdepth 1 -type d | wc -l)
if [[ $LIST_MATCHES == 0 ]]; then echo "Decoders analyzed: $total"; fi

# Decoder subdirectories with code matching pattern $1.
dirs() {
  grep -rliE "$1" --include=*.c --include=*.cc --include=*.cpp --include=*.h --include=*.hpp --include=*.inc \
      --include=*.rs --include=*.py --include=*.go --include=*.java . 2>/dev/null \
    | sed 's#^\./##' | awk -F/ 'NF>=2{print $1}' | sort -u
}

prev_layer=""
count() {
  local found n
  # grep returns 1 for an empty match set. Keep zero counts in the report.
  found=$(dirs "$2") || [[ $? == 1 ]]
  n=$(printf '%s' "$found" | grep -c . || true)
  if [[ $LIST_MATCHES == 1 ]]; then
    if [[ "$1" != "$prev_layer" ]]; then
      printf '\n## Layer %s\n\n| Block | N | Decoders |\n|---|---|---|\n' "$1"
      prev_layer="$1"
    fi
    printf '| %s | %d | %s |\n' "$3" "$n" "$(printf '%s' "$found" | paste -sd, - | sed 's/,/, /g')"
  else
    printf "%-16s %-22s %4d\n" "$1" "$3" "$n"
  fi
}

while IFS='|' read -r layer label regex; do
  [[ -z "$layer" || "$layer" == \#* ]] && continue
  count "$layer" "$regex" "$label"
done <<'TABLE'
1-frontend|FIR|\bfir\b|\bfir_|firfilter|fir[0-9]|taps
1-frontend|FFT|\bfft
1-frontend|SNR estimation|\bsnr\b
1-frontend|Correlator|correlat
1-frontend|Decimation|decimat
1-frontend|NCO / mixer|\bnco\b|mixer|rotator
1-frontend|Resampler|resampl
1-frontend|Gaussian filter|gaussian
1-frontend|RRC filter|\brrc|root.?raised
1-frontend|Squelch|squelch
1-frontend|AFC|\bafc\b
1-frontend|AGC|\bagc\b
1-frontend|DC block|dc.?(block|notch|remov)
1-frontend|Hilbert|hilbert
1-frontend|Goertzel|goertzel
2-modulation|AM envelope|envelope
2-modulation|QPSK|\bqpsk
2-modulation|FM discriminator|discriminator
2-modulation|BPSK|\bbpsk
2-modulation|FSK|\bfsk
2-modulation|GMSK / GFSK|gmsk|gfsk
2-modulation|Equalizer|equali[sz]
2-modulation|QAM|\bqam|[0-9]-?qam
2-modulation|OFDM|\bofdm
2-modulation|8PSK|8-?psk
2-modulation|LoRa / CSS|\blora|dechirp
2-modulation|4FSK / C4FM|4-?fsk|c4fm
2-modulation|pi/4-DQPSK|pi.?4|π/4
2-modulation|Gardner|gardner
2-modulation|MSK|\bmsk\b
2-modulation|DSSS|dsss|spreading
2-modulation|SSB|\bssb\b
2-modulation|AFSK|\bafsk
2-modulation|PLL|\bpll\b
2-modulation|OQPSK|oqpsk
2-modulation|MFSK|mfsk
2-modulation|Costas|costas
2-modulation|OOK|\book\b
2-modulation|APSK|apsk
2-modulation|PPM|pulse.?position|\bppm (modul|frame|pulse)
3-line|Differential|differential
3-line|Gray|\bgray
3-line|Manchester|manchester
3-line|NRZI|nrzi
3-line|Baudot / ITA2|baudot|ita2
3-line|Varicode|varicode
4-channel|Scrambler / LFSR|scrambl|\blfsr|whiten
4-channel|Interleaver|interleav
4-channel|Viterbi|viterbi
4-channel|Reed-Solomon|reed.?solomon|rs_?decode
4-channel|Convolutional code|convolutional
4-channel|LDPC|ldpc
4-channel|BCH|\bbch\b
4-channel|Golay|golay
4-channel|Hamming|hamming.?(code|\(|[0-9])
4-channel|Turbo|turbo
5-framing|CRC|\bcrc
5-framing|Sync word|sync.?word|syncword|unique.?word|preamble
5-framing|Bit stuffing|stuff
5-framing|HDLC|hdlc
5-framing|CCSDS ASM|ccsds|1acffc1d
6-protocol|ACARS|acars
6-protocol|NMEA|nmea
6-protocol|MPEG-TS|transport.?stream|\bts_proto
6-protocol|AX.25|ax\.?25
6-protocol|BCD|\bbcd\b
TABLE
