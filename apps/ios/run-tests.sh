#!/usr/bin/env bash
# Runs the app's tests on one booted simulator for .github/workflows/ios.yml, with a watchdog.
#
#   run-tests.sh SIM LOG LIMIT [XCODEBUILD TEST ARGUMENTS...]
#
# Runs `xcodebuild test-without-building` on SIM with the arguments given, writing its output to
# LOG with the time before each line, and exits with xcodebuild's status. Each test may run for
# four minutes at most (the longest takes under a minute): one that runs longer is stopped and
# named as failing, and the run goes on.
#
# Diagnostics are not collected from the simulator after the tests. xcodebuild did that after every
# run, passing ones too, and on these runners it took up to ten minutes after tests that had
# finished in under one, and once gave up after its own 600 seconds; with the boot and the uploads
# that ran jobs into their time limit. A failing test still names itself in the log.
#
# xcodebuild on these runners now and then stops making progress until the job runs out of
# time, and GitHub then cancels the job before it uploads its logs, so no stall has left a trace
# of where it stopped. After LIMIT seconds the watchdog stops it instead: it prints the last of
# the log, with how long the log had been silent, and the processes still running; keeps a
# sample of xcodebuild and the simulator's recent log beside LOG; stops xcodebuild; and exits
# 124, so that the job fails with time left to upload all of it.
set -uo pipefail

sim=$1 log=$2 limit=$3
shift 3
logs=$(dirname "$log")
mkdir -p "$logs"

(
  set -o pipefail
  xcodebuild test-without-building "$@" \
    -collect-test-diagnostics never \
    -test-timeouts-enabled YES \
    -default-test-execution-time-allowance 240 \
    -maximum-test-execution-time-allowance 240 \
    -destination "id=$sim" 2>&1 |
    perl -MPOSIX=strftime -ne 'BEGIN { $| = 1 } print strftime("%H:%M:%S ", localtime), $_'
) > "$log" &
run=$!

start=$SECONDS
while kill -0 "$run" 2> /dev/null; do
  if ((SECONDS - start >= limit)); then
    silent=$(($(date +%s) - $(stat -f %m "$log")))
    echo "::error::xcodebuild was still running after $((SECONDS - start))s, its log silent for the last ${silent}s; stopped it. The last of its log, the processes and a sample follow; the simulator's log is in the ios-log artifact."
    echo "--- the last of $log"
    tail -n 80 "$log"
    echo "--- processes"
    # shellcheck disable=SC2009 # several names, with their arguments, in one listing
    ps -axo pid,ppid,etime,%cpu,state,command | grep -E "xcodebuild|xctest|XCTest|testmanagerd|Office|launchd_sim|CoreSimulator" | grep -v -e grep -e run-tests.sh | cut -c1-220 || true
    if xcode=$(pgrep -x xcodebuild | head -n 1); then
      sample "$xcode" 5 -file "$logs/xcodebuild-sample.txt" > /dev/null 2>&1 || true
      echo "--- the main thread of xcodebuild, sampled"
      grep -m 1 -A 40 "Thread_.*DispatchQueue_1:" "$logs/xcodebuild-sample.txt" | cut -c1-200 || true
    fi
    # The simulator's own log, bounded: `log show` can itself be slow on a wedged simulator.
    perl -e 'alarm 60; exec @ARGV' xcrun simctl spawn "$sim" log show --last 5m --style compact \
      > "$logs/simulator-last-5m.log" 2>&1 || true
    # xcodebuild and the timestamping beside it; not waited for, as a test runner it started
    # may still hold the pipe open.
    pkill -TERM -x xcodebuild || true
    pkill -TERM -P "$run" || true
    sleep 5
    pkill -KILL -x xcodebuild || true
    pkill -KILL -P "$run" || true
    exit 124
  fi
  sleep 5
done

wait "$run"
