# Windows v6 preview: performance and acceptance

Based on master at 1476710af3df041a9eebb4500092be0056257663. Measurements
below are from earlier previews, not release benchmarks.

## Native Slint measurements (2026-12-16)

Three optimized --benchmark processes. Each window is opened once, then
hidden/reopened and focused three times. Median / slowest milliseconds from
native dispatch to the event loop turn after the first RedrawRequested.
This measures neither screen presentation nor readiness of network providers.
Only Settings is first in each process. Some runs overlapped Clippy.

| Native window | First redraw (3) | Reopen redraw (9) |
|---|---:|---:|
| Settings | 60 / 61 | 26 / 41 |
| Diagnostics | 57 / 68 | 19 / 23 |
| Correction | 58 / 61 | 20 / 22 |
| Drawer | 60 / 61 | 13 / 27 |
| Wizard | 46 / 48 | 15 / 19 |

Native tray initialization: 27 / 28 ms. In a separate live --startup run
the tray took 29 ms and the process working set measured 26.5 MiB before
opening Diagnostics and 40.0 MiB with Diagnostics open. No WebView2 runtime.
Unsigned x64 native installer: 10,640,814 bytes (10.15 MiB). These measurements
aren't directly comparable to the prior visible-window or JS-ready gates.

A separate post-packaging run of the final executable (not included in
the table) showed initial redraws of 101, 58, 53, 58 and 40 ms respectively.
One Settings reopen took 158 ms; the other two were 37 and 27 ms. The
cause of the outlier was not established.

## Historical v5 and Tauri measurements (2026-12-16)

Same x64 PC, WebView2 159.0.4402.55. Milliseconds, median / slowest.
Three v5 launches per mode, three optimized v6 --benchmark processes, three
reopens and focus requests per window per process. The v6 order is Settings,
Diagnostics, picker, drawer. Secondary windows benefit from a warm WebView2
environment. One run overlapped compilation. These are engineering samples,
not cold OS starts or end-to-end user click timings.

| Window | Installed v5 visible | Source v5 visible | v6 visible | v6 ready | v6 reopen visible |
|---|---:|---:|---:|---:|---:|
| Settings | 5740 / 6057 | 1168 / 1365 | 347 / 399 | 467 / 499 | 18 / 34 |
| Diagnostics | 5463 / 6336 | 1111 / 1211 | 118 / 144 | 171 / 216 | 17 / 24 |
| Correction | 2901 / 3469 | 687 / 1076 | 121 / 129 | 166 / 189 | 20 / 25 |
| Drawer | not sampled | not sampled | 156 / 218 | 219 / 424 | 15 / 19 |

Installed first Settings / next opens: 5740, 3343, 6057 ms. Source: 1365,
1168, 1056 ms. Python child entry / runtime imported medians: Settings
53 / 515 ms, Diagnostics 59 / 527 ms, picker 53 / 509 ms. v5 measured from
helper invocation to first visible titled process window; the first installed
Settings close interrupted WebView2 initialization. No v5 control-ready or
installed import timings inferred. v6 starts at native dispatch, logs show
return and first frontend ready signal (not every async result). Already-open
focus returned in under 1 ms; not a paint measurement. Tray creation in
isolated benchmark: 18 / 24 ms from main. Live single-instance registration
and cold Diagnostics were slower: 199 ms tray, 437 ms Diagnostics ready.
v5 tray cold start not measured: an existing user instance was left in place.

Summed process working sets in MiB, not private memory. v5 installed idle
104.4, optimized v6 tray-only 22.2. Keeping hidden Diagnostics indefinitely
initially cost 370 MiB including WebView2. After adding 30 s idle disposal,
observed seven processes drop to one at 37.4 MiB; next Diagnostics ready in
384 ms. A six-second stable idle sample showed v5 0.26% vs v6 0.00% of one
core. Too short to establish a CPU improvement; shared pages can be counted
multiple times. v5.1.0 published installer size from release record 75,134,005
bytes; v6 unsigned local NSIS preview approximately 3.56 MiB, excluding shared
WebView2. Feature sets are not yet identical.

## Backlog trace

1. Compiled native Slint components replace all webviews. Reuse models
   except the picker, which drops draft and search state when closed.
2. Mode parsed before UI initialization; named events route secondary launches.
3. Revisioned public Settings snapshot; status changes update the source label.
   Complex form imports preserve dirty edits. No 2.5 s config timer.
4. Picker opens on snapshot; generation and cancellation guard late results.
   Manual editing works without providers by design. Offline live searches
   and rapid song changes still need an Amazon session.
5. Native async commands, latest-value channels, cancel pending work on
   privacy, two-second Discord quit budget. Quit with a window open tested.
6. Diagnostics receives changes and bounded redacted session events; no log timer or overlapping snapshot requests.
7. Cached public config separate from DPAPI, explicit public import, revision
   lock and atomic commit. Dimension writes debounced 650 ms.
8. Tray registered before workers. Native file dialogs replace PowerShell.
   Dialog timings and startup registration writes not tested on this account.
9. Persistent SMTC subscriptions with recovery, optional timed toast work,
   async enrichment, monotonic listening clock. No live song was playing;
   track-to-Discord timing is not established.
10. Native process enumeration, retained process handles and listener checks,
    pinned CDP target with expiry, backoff and separate launch path. No
    automatic force-restart. Store launch and live Amazify coexistence untested.
11. In-memory latest status, changed-only visible window notifications and
    bounded session log; no per-tick status file or credential refresh.
    Existing Amazify protocol 1 receives a sanitized read-only summary on the validated session. No historical log rotation.
12. Button clear retained; interruptible 350 ms handoff, mock pipe checks.
    Read-only standalone widget gated on verified CDP and stable DOM. Sends
    changes with a 12 s liveness refresh. Real button refresh, overlay layout
    and CDP cold-start playback are still release gates.

## Reproduce

From the repository root run `cargo test --workspace --locked`, then
`.\tools\build-native.ps1`.
Launch target/release/amazon-music-rpc-v6.exe --benchmark with stderr redirected
to a file. For v5, tools/baseline.py requires the Windows v5 dependencies and
psutil in the benchmarking interpreter.

Native manual checks completed: first-run wizard through Finish, fallback
and Skip, Settings toggle and Save, drawer privacy toggle, Diagnostics and
Tests dialog, live Discord handshake with no media, single-instance routing,
drawer to picker with no media, and --quit with windows open. The installed
Amazify bridge manifest was checked at 6.0.0-dev.1; live plugin rendering was
not verified. Still required: tray icon clicks in Explorer, high-DPI multi-monitor
checks, playback and skip/seek/pause, privacy during a slow lookup, offline
picker, service authorization/submission, actual install/uninstall and upgrade,
and long-duration idle and resource checks.
