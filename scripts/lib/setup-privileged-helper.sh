#!/usr/bin/env bash
# Shared privileged-helper build, verification and installation logic for
# nwtop and dwtop wrapper scripts.
#
# Callers set HELPER_* configuration variables, then invoke helper_setup_main "$@".
# Trust boundary: root runs the caller script from the user's checkout or
# release archive and installs the binary built/shipped there.
# shellcheck shell=bash

: "${HELPER_NAME:?HELPER_NAME must be set}"
: "${HELPER_BINARY_NAME:?HELPER_BINARY_NAME must be set}"
: "${HELPER_DESTINATION:?HELPER_DESTINATION must be set}"
: "${HELPER_RECEIPT:?HELPER_RECEIPT must be set}"
: "${HELPER_CAPS:?HELPER_CAPS must be set}"

HELPER_EXTENDED_CAPS="${HELPER_EXTENDED_CAPS:-}"
HELPER_EXTENDED_FLAG="${HELPER_EXTENDED_FLAG:-}"
HELPER_EXTENDED_FEATURE="${HELPER_EXTENDED_FEATURE:-}"
HELPER_REASSIGN_FLAG="${HELPER_REASSIGN_FLAG:---reassign-group}"
HELPER_ACCESS_DESCRIPTION="${HELPER_ACCESS_DESCRIPTION:-required capabilities}"
HELPER_THREAT_DESCRIPTION="${HELPER_THREAT_DESCRIPTION:-Every member could use the privileged helper.}"
HELPER_START_COMMAND="${HELPER_START_COMMAND:-$HELPER_NAME}"
HELPER_COPY_LIMIT_MIB="${HELPER_COPY_LIMIT_MIB:-256}"
HELPER_ACCOUNT_TIMEOUT="${HELPER_ACCOUNT_TIMEOUT:-10}"
HELPER_ACCOUNT_LIMIT="${HELPER_ACCOUNT_LIMIT:-100000}"
HELPER_PREPARE_EXTENDED="${HELPER_PREPARE_EXTENDED:-}"

staged_binary=''
staged_receipt=''

fail() { printf '%s\n' "$*" >&2; exit 1; }
cleanup() {
    for staged in "$staged_binary" "$staged_receipt"; do
        if [[ -n "$staged" && ( -e "$staged" || -L "$staged" ) ]]; then
            rm -- "$staged"
        fi
    done
}
trap cleanup EXIT

safe_directory() {
    local directory="$1" owner mode
    [[ -d "$directory" && ! -L "$directory" ]] || fail "Unsafe helper directory: $directory"
    read -r owner mode < <(stat -c '%u %a' -- "$directory")
    if [[ "$owner" != 0 ]] || (( (8#$mode & 0022) != 0 )); then
        fail "Helper directory must be root-owned and not writable by others: $directory"
    fi
}

# Prints why members of the group other than the account could use the
# helper, and succeeds if they could or this cannot be ruled out.
group_shared() {
    local uid="$1" gid="$2" user group members member other accounts count
    local -a listed=()
    user="$(id -un -- "$uid" 2>/dev/null)" || { printf 'account %s has no name\n' "$uid"; return 0; }
    if ! IFS=: read -r group _ _ members < <(timeout "$HELPER_ACCOUNT_TIMEOUT" getent group "$gid"); then
        printf 'group %s cannot be resolved\n' "$gid"
        return 0
    fi
    # Without a user private group (named like the account), membership in
    # directory groups such as "users" or "domain users" cannot be enumerated.
    if [[ "$group" != "$user" ]]; then
        printf 'group %s is not the private group of %s\n' "$group" "$user"
        return 0
    fi
    IFS=, read -ra listed <<< "$members"
    for member in "${listed[@]}"; do
        if [[ -n "$member" && "$member" != "$user" ]]; then
            printf 'group %s also lists %s\n' "$group" "$member"
            return 0
        fi
    done
    # Accounts with this primary group. Directory services can list very many
    # accounts: bound both time and entry count, stopping at the first other one.
    if accounts="$(timeout "$HELPER_ACCOUNT_TIMEOUT" getent passwd | head -n "$((HELPER_ACCOUNT_LIMIT + 1))")" \
        && count="$(wc -l <<<"$accounts")" && (( count <= HELPER_ACCOUNT_LIMIT )); then
        other="$(awk -F: -v gid="$gid" -v uid="$uid" '$4 == gid && $3 != uid { print $1; exit }' <<<"$accounts")"
        if [[ -n "$other" ]]; then
            printf 'account %s also has primary group %s\n' "$other" "$group"
            return 0
        fi
    else
        printf 'the account list could not be read completely\n'
        return 0
    fi
    return 1
}

check_group() {
    local uid="$1" gid="$2" allow_shared="$3" reassign="$4" reason current
    if [[ -e "$HELPER_DESTINATION" && ! -L "$HELPER_DESTINATION" ]]; then
        current="$(stat -c '%g' -- "$HELPER_DESTINATION")"
        if [[ "$current" != "$gid" && "$reassign" != 1 ]]; then
            fail "The installed helper grants access to group $(getent group "$current" | cut -d: -f1 || true) ($current); installing for group $gid would revoke it. Rerun with $HELPER_REASSIGN_FLAG to move access."
        fi
    fi
    if [[ "$allow_shared" != 1 ]] && reason="$(group_shared "$uid" "$gid")"; then
        fail "Refusing to grant helper access to a possibly shared group: $reason. $HELPER_THREAT_DESCRIPTION Use a user private group, or rerun with --allow-shared-group if all members are trusted."
    fi
}

check_destination() {
    local owner mode recorded actual
    if [[ -e "$HELPER_RECEIPT" || -L "$HELPER_RECEIPT" ]]; then
        [[ -f "$HELPER_RECEIPT" && ! -L "$HELPER_RECEIPT" ]] || fail "Unsafe helper receipt: $HELPER_RECEIPT"
        read -r owner mode < <(stat -c '%u %a' -- "$HELPER_RECEIPT")
        if [[ "$owner" != 0 ]] || (( (8#$mode & 0022) != 0 )); then
            fail "Unsafe helper receipt permissions: $HELPER_RECEIPT"
        fi
    fi
    if [[ -e "$HELPER_DESTINATION" || -L "$HELPER_DESTINATION" ]]; then
        [[ -f "$HELPER_DESTINATION" && ! -L "$HELPER_DESTINATION" && -f "$HELPER_RECEIPT" ]] || fail "Refusing to replace an untracked helper: $HELPER_DESTINATION"
        read -r owner mode < <(stat -c '%u %a' -- "$HELPER_DESTINATION")
        if [[ "$owner" != 0 ]] || (( (8#$mode & 0022) != 0 )); then
            fail "Unsafe existing helper permissions: $HELPER_DESTINATION"
        fi
        recorded="$(cat -- "$HELPER_RECEIPT")"
        read -r actual _ < <(sha256sum -- "$HELPER_DESTINATION")
        [[ "$recorded" =~ ^[[:xdigit:]]{64}$ && "$actual" == "$recorded" ]] || fail "Refusing to overwrite a changed helper: $HELPER_DESTINATION"
    fi
}

helper_install_root() {
    (( EUID == 0 && $# == 7 )) || fail 'Internal installation requires root, --install and seven parameters.'
    # Do not inherit tool lookup or a permissive umask from the invoking user.
    export PATH=/usr/sbin:/usr/bin:/sbin:/bin
    umask 077
    local binary="$1"
    local owner_uid="$2"
    local owner_gid="$3"
    local expected_digest="$4"
    local allow_shared="$5"
    local reassign="$6"
    local extended="$7"
    local capabilities="$HELPER_CAPS"
    local destination_dir installed_digest

    [[ "$owner_uid" =~ ^[0-9]+$ && "$owner_uid" != 0 && "$owner_gid" =~ ^[0-9]+$ && "$owner_gid" != 0 ]] || fail 'Helper access must belong to a non-root user and primary group.'
    [[ "$allow_shared" =~ ^[01]$ && "$reassign" =~ ^[01]$ && "$extended" =~ ^[01]$ ]] || fail 'Invalid installation options.'
    if [[ "$extended" == 1 ]]; then
        [[ -n "$HELPER_EXTENDED_CAPS" ]] || fail 'Extended mode is not supported by this helper.'
        capabilities="$HELPER_EXTENDED_CAPS"
    fi
    [[ "$(id -g -- "$owner_uid")" == "$owner_gid" ]] || fail 'Helper group must be the specified primary group.'
    # Sanity checks only: the digest of the root-owned copy is what counts.
    [[ "$expected_digest" =~ ^[[:xdigit:]]{64}$ && -f "$binary" && ! -L "$binary" ]] || fail 'Invalid helper build or digest.'
    [[ "$(stat -c '%u' -- "$binary")" == "$owner_uid" ]] || fail 'Helper build must be owned by the requesting user.'
    command -v setcap >/dev/null || fail 'Install libcap2-bin (setcap) before helper setup.'
    command -v getcap >/dev/null || fail 'Install libcap2-bin (getcap) before helper setup.'

    destination_dir="$(dirname -- "$HELPER_DESTINATION")"
    local dir=/ component
    for component in /usr /usr/local; do safe_directory "$component"; done
    safe_directory "$dir"
    if [[ ! -e "$destination_dir" && ! -L "$destination_dir" ]]; then
        install -d -o 0 -g 0 -m 755 "$destination_dir"
    fi
    safe_directory "$destination_dir"
    check_destination
    check_group "$owner_uid" "$owner_gid" "$allow_shared" "$reassign"
    staged_binary="$(mktemp "${destination_dir}/.${HELPER_BINARY_NAME}.XXXXXX")"
    staged_receipt="$(mktemp "${destination_dir}/.${HELPER_BINARY_NAME}-receipt.XXXXXX")"
    # Copy once into a root-only file without following a final symlink, bounded
    # in size, then verify exactly those bytes before any group may read or
    # execute them.
    chmod 700 -- "$staged_binary"
    dd if="$binary" of="$staged_binary" iflag=nofollow,fullblock bs=1M count="$HELPER_COPY_LIMIT_MIB" status=none || fail 'Cannot read the helper build.'
    read -r installed_digest _ < <(sha256sum -- "$staged_binary")
    [[ "$installed_digest" == "$expected_digest" ]] || fail 'Helper build changed during setup; rerun as your regular user.'
    printf '%s\n' "$installed_digest" > "$staged_receipt"
    # Ownership changes clear file capabilities, so set them last.
    chgrp -- "$owner_gid" "$staged_binary"
    chmod 750 -- "$staged_binary"
    setcap "$capabilities" "$staged_binary"
    setcap -v "$capabilities" "$staged_binary" >/dev/null
    check_destination
    check_group "$owner_uid" "$owner_gid" "$allow_shared" "$reassign"
    mv -T -- "$staged_binary" "$HELPER_DESTINATION"
    staged_binary=''
    mv -T -- "$staged_receipt" "$HELPER_RECEIPT"
    staged_receipt=''
    printf 'Installed root-owned %s helper for primary group %s.\n' "$HELPER_NAME" "$owner_gid"
    getcap "$HELPER_DESTINATION"
    printf 'Start normally: %s\n' "$HELPER_START_COMMAND"
}

helper_setup_main() {
    local caller_script="$1"
    shift
    if [[ "${1:-}" == --install ]]; then
        shift
        helper_install_root "$@"
        exit 0
    fi

    local usage="Usage: $caller_script"
    if [[ -n "$HELPER_EXTENDED_FLAG" ]]; then
        usage+=" [$HELPER_EXTENDED_FLAG]"
    fi
    usage+=" [--allow-shared-group] [$HELPER_REASSIGN_FLAG]"

    local allow_shared=0 reassign=0 extended=0 option
    for option in "$@"; do
        case "$option" in
            --allow-shared-group) allow_shared=1 ;;
            "$HELPER_REASSIGN_FLAG") reassign=1 ;;
            *)
                if [[ -n "$HELPER_EXTENDED_FLAG" && "$option" == "$HELPER_EXTENDED_FLAG" ]]; then
                    extended=1
                else
                    fail "$usage"
                fi
                ;;
        esac
    done
    (( EUID != 0 )) || fail 'Start this script as your regular user; it requests administrator authentication only for installation.'
    # Fail before building and authenticating; the root phase checks again.
    check_group "$(id -u)" "$(id -g)" "$allow_shared" "$reassign"
    local repo_dir prebuilt=0 binary digest
    repo_dir="$(cd -- "$(dirname -- "$caller_script")/.." && pwd -P)"
    # A release archive ships bin/<helper> instead of the source tree.
    if [[ -f "$repo_dir/bin/$HELPER_BINARY_NAME" && ! -e "$repo_dir/Cargo.toml" ]]; then
        prebuilt=1
    fi
    local -a build_options=()
    if (( extended && prebuilt )); then
        fail 'Release archives contain the standard build; build from source for extended attribution.'
    fi
    if (( extended )); then
        if [[ -n "$HELPER_PREPARE_EXTENDED" ]]; then
            "$HELPER_PREPARE_EXTENDED"
        fi
        if [[ -n "$HELPER_EXTENDED_FEATURE" ]]; then
            build_options=(--features "$HELPER_EXTENDED_FEATURE")
        fi
    fi
    if (( prebuilt )); then
        binary="$repo_dir/bin/$HELPER_BINARY_NAME"
    else
        cargo build --release --locked "${build_options[@]}" --bin "$HELPER_BINARY_NAME" --manifest-path "$repo_dir/Cargo.toml" --target-dir "$repo_dir/target"
        binary="$repo_dir/target/release/$HELPER_BINARY_NAME"
    fi
    read -r digest _ < <(sha256sum -- "$binary")
    printf 'One-time setup: install %s with %s.\n' "$HELPER_DESTINATION" "$HELPER_ACCESS_DESCRIPTION"
    if (( extended )); then
        printf 'Extended attribution (experimental) also grants BPF, PERFMON and NET_ADMIN capabilities for socket events and conntrack.\n'
        printf 'To remove those extra capabilities, rerun both installation scripts without %s.\n' "$HELPER_EXTENDED_FLAG"
    fi
    printf 'Every member of your primary group (%s) can use it. The terminal UI stays unprivileged.\n' "$(id -gn)"
    printf 'Authenticating trusts this checkout or release archive: the administrator runs this script and installs your binary.\n'
    if command -v pkexec >/dev/null 2>&1; then
        exec pkexec /usr/bin/bash "$caller_script" --install "$binary" "$(id -u)" "$(id -g)" "$digest" "$allow_shared" "$reassign" "$extended"
    elif command -v sudo >/dev/null 2>&1; then
        exec sudo /usr/bin/bash "$caller_script" --install "$binary" "$(id -u)" "$(id -g)" "$digest" "$allow_shared" "$reassign" "$extended"
    else
        fail 'Administrator authentication is unavailable; install pkexec or sudo to perform the one-time setup.'
    fi
}
