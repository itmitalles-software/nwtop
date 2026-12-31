#!/usr/bin/env bash
# Build as the regular user; install only a fixed, reviewed helper as root.
# The administrator who authenticates trusts this checkout or release archive:
# the root phase runs this user-writable script and installs the user's binary.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"

# shellcheck disable=SC2034 # Consumed by scripts/lib/setup-privileged-helper.sh.
HELPER_NAME=nwtop
# shellcheck disable=SC2034
HELPER_BINARY_NAME=nwtop-collector
# shellcheck disable=SC2034
HELPER_DESTINATION=/usr/local/libexec/nwtop-collector
# shellcheck disable=SC2034
HELPER_RECEIPT=/usr/local/libexec/.nwtop-collector.sha256
# shellcheck disable=SC2034
HELPER_CAPS=cap_dac_read_search,cap_net_raw,cap_sys_ptrace=ep
# shellcheck disable=SC2034
HELPER_EXTENDED_CAPS=cap_dac_read_search,cap_net_raw,cap_sys_ptrace,cap_net_admin,cap_bpf,cap_perfmon=ep
# shellcheck disable=SC2034
HELPER_EXTENDED_FLAG=--extended-attribution
# shellcheck disable=SC2034
HELPER_EXTENDED_FEATURE=ebpf
# shellcheck disable=SC2034
HELPER_REASSIGN_FLAG=--reassign-group
# shellcheck disable=SC2034
HELPER_ACCESS_DESCRIPTION="capture and /proc read capabilities"
# shellcheck disable=SC2034
HELPER_THREAT_DESCRIPTION="Every member could monitor system-wide traffic and process names."
# shellcheck disable=SC2034
HELPER_START_COMMAND=nwtop
# shellcheck disable=SC2034
HELPER_PREPARE_EXTENDED=prepare_nwtop_extended

prepare_nwtop_extended() {
    local bpf_clang="${NWTOP_BPF_CLANG:-clang}"
    if ! command -v "$bpf_clang" >/dev/null 2>&1 ||
        ! "$bpf_clang" --print-targets 2>/dev/null | grep -q 'bpfel'; then
        fail 'Extended attribution requires clang with the bpfel target; install clang or set NWTOP_BPF_CLANG.'
    fi
    if ! "$bpf_clang" -E -x c - >/dev/null 2>&1 <<'HEADERS'
#include <linux/types.h>
#include <bpf/bpf_helpers.h>
#include <bpf/bpf_core_read.h>
#include <bpf/bpf_tracing.h>
HEADERS
    then
        fail 'Extended attribution requires libbpf-dev and Linux UAPI headers; install these build dependencies first.'
    fi
}

# shellcheck source=scripts/lib/setup-privileged-helper.sh
source "$script_dir/lib/setup-privileged-helper.sh"
helper_setup_main "$script_dir/setup-capture.sh" "$@"
