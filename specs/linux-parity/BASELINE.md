# Go CLI compatibility baseline for Linux 1.0.x

These are historical inputs to the Rust port. The [stable CLI contract](PRODUCT.md) governs current behavior. The pinned public revision is sufficient to reproduce the upstream comparison; local fingerprints below explain additional decisions. Keep reference binaries and private inputs outside the repository.

| Source | Identity | How to use it |
| --- | --- | --- |
| [thewildhive/go-motd](https://github.com/thewildhive/go-motd/tree/a3f6e1b4f65f5879f1c575ee731880e0f828d6e5) | `a3f6e1b4f65f5879f1c575ee731880e0f828d6e5`, release manifest 3.3.0 | Primary executable, protocol, terminal and distribution reference. Use a separate checkout at this SHA. |
| Sibling `../go-motd` | working tree based on `7d26b5befa4fbcf4e08de4c07e5ae9d6e20395ba` | Includes uncommitted drive reporting and an older implementation of several shared features. HEAD alone does not reproduce it. Do not reset or build into this checkout. |
| Cached remote in sibling | `f87b9cad361a5428ba1265d35a36b7f5e715173f` (3.2.2) | Behind live upstream at inspection; using it alone would miss the published drive contract. |

## Compatibility decisions

Preserve capabilities, not regressions. The product contract governs intentional differences; otherwise the pinned executable beats prose, then the local implementation supplies missing functionality. New upstream changes require a reviewed spec change.

| Area | Decision and reason |
| --- | --- |
| Identity | Keep `motd`, its version line format, config locations, integration paths and standalone asset basenames. Rust started at 1.0.0. Isolate the version cache, updates, release keys, package name and APT source. Comparing Go 3.x and Rust 1.x as upgrades would break migration. |
| Drives | Both implementations show the same fresh, degraded, stale and unavailable states. Preserve the local reader's UTF-8 rejection. Use upstream's stricter producer contract: UTC `Z`, printable ASCII labels of 1-32 bytes without edge spaces, known fields only. Local also accepts other zero offsets, longer printable Unicode and extra fields; those are not producer v1. |
| Reboot and packages | Include the upstream reboot marker, Debian management lockout, verified installers, signed release and APT distribution even though the local tree lacks parts of them. Preserve the local standalone experience. |
| Rendering | Adopt upstream spacing, cell-aware labels and full color suppression. The local figlet banner still emitted ANSI under `-no-color`. Keep full names in JSON. |
| Media | Take the first 32 eligible instances per kind, not the first 32 array positions. Bound workers at eight. Follow upstream's refusal of redirects to protect request credentials. |
| Config | Upstream rejects non-regular files and top-level null, supports `configure -config` and refuses destructive edits of malformed input. Preserve nullable service lists written by Go. No YAML conversion or Docker probing. |
| Documentation vs executable | The container spec mentions `-debug`; the flag is `-d`. The wizard title mentions toggles but editing existing instances preserves `enabled`; the config file controls it. Drive health is file-configured, not a wizard question. `-json` is a compact set of data fields, not a dump of terminal metrics. The Go installer creates a sample even though the binary needs no config; migration must not shadow an existing system config. |

### Rust-specific behavior

- The CLI renders four embedded FIGlet fonts and supports the optional `header` section. Omit that section in a shared Go file. A partial wizard input now cancels instead of saving defaults on EOF.
- Distinct interactive logind UIDs replace reliance on `who` when the system bus works. The Rust agent can supply monthly traffic on the terminal status request. Local `who` and vnStat remain fallbacks. Neither source expands report JSON.
- Both consumers reject `workloads:null`. The [producer decision](../agent/linux-parity/BASELINE.md) distinguishes an observed empty array from a failed request.
- Rust packages, cache, release signatures and APT origin are independent. An operator switches between publishers; a version comparison cannot authorize it.

Local reader fingerprints (SHA-256) for identifying the uncommitted behavior:

```text
31159198a16c1e04286e8a7e67b8b34bb8558e7b48acf66f97883847ebba999e  drive_health.go
44b6d5128d0bef0592e3622a543b319502c830c91762001147a2c15bf084e77f  drive_health_linux.go
def3958b509f66f3b576338b1677e5774207dc4d646c3d604aad7126e6b8132d  main.go
331aa6d7315610d0fc6a6058a110254615f388842d42714084008cd0fa6d0df4  report.go
```

## Observed reference runs

On Linux arm64, built each real CLI outside its checkout with `mise exec go@1.27.4 -- go -C <upstream> build -buildvcs=false -o <out>/go-motd-upstream .` and the corresponding local build with `go@1.27.2`. Both builds exited 0. These observations establish the Go baseline only.

* Both `-no-config -json -d` invocations returned 0. Stdout was the document below; stderr reported `[DEBUG] Config loading skipped by -no-config` and `[DEBUG] Using system-only defaults`.
* With a disposable `XDG_CACHE_HOME`, `-no-config -no-color` showed the short hostname, System Information, then Services & Resources. Both showed `OS Release............: Debian GNU/Linux 13 (trixie)` and `Logged in users.......: 1`. The local banner color difference above was visible on this host.
* Upstream `check-config -config <upstream>/config.json.sample -json` returned 0 with `ok: true` and two warnings, missing default socket followed by unreadable tank directory. `check-config -h` printed flag usage and exited 2.
* Upstream `-json -services unknown -no-config` printed `Error: unknown service "unknown"` and exited 1. A failed report invocation does not promise a JSON document.

```json
{
  "version": "dev",
  "system": {}
}
```
