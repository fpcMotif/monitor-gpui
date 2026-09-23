#!/bin/sh
# Read-only, external measurement of an already running monitor-gpui process.
set -eu
set -f
PATH=/usr/bin:/bin:/usr/sbin:/sbin:${PATH-}
export PATH

pid=${1-}
artifact=${2-}
duration=${3-30}
artifact_ready=0

fail() {
    printf 'FAIL: %s\n' "$1" >&2
    if [ "$artifact_ready" -eq 1 ]; then
        printf 'status: FAIL %s\n' "$1" >> "$artifact"
    fi
    exit 1
}

quote() {
    value=$1
    printf "'"
    while :; do
        case $value in
            *"'"*)
                prefix=${value%%"'"*}
                printf "%s'\\''" "$prefix"
                value=${value#*"'"}
                ;;
            *)
                printf "%s'" "$value"
                break
                ;;
        esac
    done
}

if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
    fail 'usage: sh scripts/measure.sh PID OUTPUT_PATH [SECONDS]'
fi
case $pid in
    ''|*[!0-9]*) fail 'PID must be a positive integer' ;;
esac
[ "$pid" -gt 0 ] || fail 'PID must be positive'
case $duration in
    ''|*[!0-9]*) fail 'duration must be an integer from 1 to 300 seconds' ;;
    0*) fail 'duration must not have a leading zero' ;;
esac
[ "$duration" -ge 1 ] && [ "$duration" -le 300 ] ||
    fail 'duration must be from 1 to 300 seconds'
[ -n "$artifact" ] || fail 'output path is required'

command -v ps >/dev/null 2>&1 || fail 'ps is unavailable'
command -v shasum >/dev/null 2>&1 || fail 'shasum is unavailable'
command -v sw_vers >/dev/null 2>&1 || fail 'this script requires macOS'
command -v sysctl >/dev/null 2>&1 || fail 'sysctl is unavailable'

owner=$(ps -p "$pid" -o uid= 2>/dev/null | awk 'NR == 1 { print $1 }')
[ -n "$owner" ] || fail 'PID does not exist or cannot be inspected'
[ "$owner" = "$(id -u)" ] || fail 'PID is not owned by the current user'
executable=$(ps -p "$pid" -o comm= 2>/dev/null) || fail 'cannot inspect executable'
case $executable in
    /*/monitor-gpui) ;;
    *) fail 'PID is not a monitor-gpui executable with a resolvable path' ;;
esac
[ -f "$executable" ] && [ -x "$executable" ] ||
    fail 'monitor-gpui executable is no longer readable and executable'
started=$(ps -p "$pid" -o lstart= 2>/dev/null) || fail 'cannot inspect process start time'
[ -n "$started" ] || fail 'process start time is unavailable'
binary_hash=$(shasum -a 256 "$executable" 2>/dev/null | awk 'NR == 1 { print $1 }')
[ -n "$binary_hash" ] || fail 'cannot hash monitor-gpui executable'

umask 077
if (set -C; : > "$artifact") 2>/dev/null; then
    artifact_ready=1
else
    fail 'output path already exists or cannot be created'
fi
trap 'fail "measurement interrupted"' INT TERM

command_line="sh $(quote "$0") $(quote "$pid") $(quote "$artifact") $(quote "$duration")"
{
    printf 'monitor-gpui external performance measurement\n'
    printf 'command: %s\n' "$command_line"
    printf 'date_utc: %s\n' "$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
    printf 'binary_sha256: %s\n' "$binary_hash"
    printf 'macos_version: %s\n' "$(sw_vers -productVersion)"
    printf 'macos_build: %s\n' "$(sw_vers -buildVersion)"
    printf 'architecture: %s\n' "$(uname -m)"
    printf 'logical_cores: %s\n' "$(sysctl -n hw.logicalcpu)"
    printf 'physical_memory_bytes: %s\n' "$(sysctl -n hw.memsize)"
    printf 'toolchain: macOS bundled /bin/sh, /bin/ps, /usr/bin/awk, /bin/date\n'
    if command -v mise >/dev/null 2>&1; then
        printf 'mise_version: %s\n' "$(mise --version)"
    fi
    printf 'duration_target_seconds: %s\n' "$duration"
    printf 'budget_avg_cpu_percent: 5.00\n'
    printf 'budget_peak_rss_mib: 512.00\n'
} >> "$artifact"

record_sample() {
    current_owner=$(ps -p "$pid" -o uid= 2>/dev/null | awk 'NR == 1 { print $1 }')
    current_executable=$(ps -p "$pid" -o comm= 2>/dev/null) ||
        fail 'process exited during measurement'
    current_started=$(ps -p "$pid" -o lstart= 2>/dev/null) ||
        fail 'process exited during measurement'
    [ "$current_owner" = "$owner" ] &&
        [ "$current_executable" = "$executable" ] &&
        [ "$current_started" = "$started" ] ||
        fail 'process exited or PID identity changed during measurement'

    stats=$(ps -p "$pid" -o time= -o rss= 2>/dev/null) ||
        fail 'process exited or ps counters became unavailable'
    # ps returns two numeric columns, and pathname expansion is disabled above.
    # shellcheck disable=SC2086
    set -- $stats
    [ "$#" -eq 2 ] || fail 'ps returned missing CPU time or RSS'
    cpu_time=$1
    rss_kib=$2
    case $rss_kib in
        ''|*[!0-9]*) fail 'ps returned invalid RSS' ;;
    esac
    wall_epoch=$(date +%s)
    printf 'sample %s %s %s\n' "$wall_epoch" "$cpu_time" "$rss_kib" >> "$artifact"
}

record_sample
end_epoch=$(($(date +%s) + duration))
while [ "$(date +%s)" -lt "$end_epoch" ]; do
    sleep 1
    record_sample
done

final_hash=$(shasum -a 256 "$executable" 2>/dev/null | awk 'NR == 1 { print $1 }')
[ "$final_hash" = "$binary_hash" ] || fail 'executable changed on disk during measurement'

if summary=$(awk '
    function cpu_seconds(value, parts, days, n, i, total, day_parts) {
        days = 0
        if (index(value, "-") > 0) {
            if (split(value, day_parts, "-") != 2 || day_parts[1] !~ /^[0-9]+$/)
                return -1
            days = day_parts[1] + 0
            value = day_parts[2]
        }
        n = split(value, parts, ":")
        if (n < 2 || n > 3)
            return -1
        total = 0
        for (i = 1; i <= n; i++) {
            if (parts[i] !~ /^[0-9]+([.][0-9]+)?$/)
                return -1
            total = total * 60 + parts[i]
        }
        return days * 86400 + total
    }
    $1 == "sample" {
        if (NF != 4 || $2 !~ /^[0-9]+$/ || $4 !~ /^[0-9]+$/) {
            invalid = 1
            next
        }
        cpu = cpu_seconds($3)
        if (cpu < 0) {
            invalid = 1
            next
        }
        if (count == 0) {
            first_wall = $2 + 0
            first_cpu = cpu
        } else {
            wall_delta = $2 - previous_wall
            cpu_delta = cpu - previous_cpu
            if (wall_delta <= 0 || cpu_delta < 0) {
                invalid = 1
                next
            }
            interval_cpu = 100 * cpu_delta / wall_delta
            if (interval_cpu > peak_cpu)
                peak_cpu = interval_cpu
        }
        count++
        previous_wall = $2 + 0
        previous_cpu = cpu
        rss_sum += $4
        if ($4 > peak_rss)
            peak_rss = $4
    }
    END {
        if (invalid || count < 2 || previous_wall <= first_wall) {
            print "status: FAIL invalid counters or fewer than two valid samples"
            exit 1
        }
        avg_cpu = 100 * (previous_cpu - first_cpu) / (previous_wall - first_wall)
        avg_rss_mib = rss_sum / count / 1024
        peak_rss_mib = peak_rss / 1024
        printf "samples: %d\n", count
        printf "measured_seconds: %d\n", previous_wall - first_wall
        printf "average_cpu_percent: %.2f\n", avg_cpu
        printf "peak_interval_cpu_percent: %.2f\n", peak_cpu
        printf "average_rss_mib: %.2f\n", avg_rss_mib
        printf "peak_rss_mib: %.2f\n", peak_rss_mib
        if (avg_cpu > 5 || peak_rss_mib > 512) {
            print "status: FAIL performance budget exceeded"
            exit 1
        }
        print "status: PASS performance budgets met"
    }
' "$artifact"); then
    printf '%s\n' "$summary" >> "$artifact"
    printf '%s\n' "$summary"
else
    printf '%s\n' "$summary" >> "$artifact"
    printf '%s\n' "$summary" >&2
    exit 1
fi
