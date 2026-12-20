<a name="top"></a>

<div align="center">

<img src="resources/images/kopperdigger-logo.jpg" alt="KopperDigger logo" height="240" />

# KopperDigger

**`kidig-mcp` — the free AI-assisted PCB design server for KiCAD 10, a community fork of Konnect**

[![CI](https://github.com/the78mole/KopperDigger/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/the78mole/KopperDigger/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/the78mole/KopperDigger?label=release)](https://github.com/the78mole/KopperDigger/releases/latest)
[![KiCad PCM](https://img.shields.io/badge/KiCad%20PCM-repository.json-314CB0)](https://the78mole.github.io/KiCAD-Mole-Library/repository.json)
[![KiCad](https://img.shields.io/badge/KiCad-10-314CB0)](https://www.kicad.org/)
[![License: AGPL-3.0](https://img.shields.io/github/license/the78mole/KopperDigger)](LICENSE)
[![Renovate](https://img.shields.io/badge/renovate-enabled-brightgreen.svg)](https://renovatebot.com)
[![Sourcery](https://img.shields.io/badge/Sourcery-Reviews-FF7A00)](https://sourcery.ai)

</div>

> [!NOTE]
> **This is an actively maintained, independent fork.** KopperDigger is a fork of
> Konnect. The original Konnect
> repository ([mixelpixx/Konnect](https://github.com/mixelpixx/Konnect)) stopped
> development in November 2026, when its authors moved on to a commercial,
> closed-source successor (Konnect-EDA by Orchis.ai LLC). This fork continues the
> last free state of that code under the original
> [GNU AGPL-3.0](LICENSE) and stays free software for everyone.
>
> This fork is **not affiliated with, endorsed by, or supported by** the original
> authors or Orchis.ai LLC. Please report problems with this fork
> [here](https://github.com/the78mole/KopperDigger/issues), not upstream.

### Credits

KopperDigger is based on Konnect, which was created by [mixelpixx](https://github.com/mixelpixx),
[neusse](https://github.com/neusse) and the many contributors to the original
repository — see the git history for everyone who built it. Their copyright
notices are kept intact. Konnect itself grew out of the MIT-licensed
[KiCAD-MCP-Server](https://github.com/mixelpixx/KiCAD-MCP-Server). Third-party
code and data are listed in [THIRD_PARTY.md](THIRD_PARTY.md), and the changes
made in this fork, including the rename from Konnect to KopperDigger, are
described in [NOTICE.md](NOTICE.md).

## Open source, forever

**KopperDigger is and will always remain free and open source software.** This
repository will never be turned into a paid or commercial product, will never be
relicensed under a proprietary or "source-available" license, and its source
code will never be closed. Every version, now and in the future, is published
here under the GNU AGPL-3.0.

This is not just a promise. It is built into how the project is set up:

- **No CLA, no relicensing rights.** Contributors keep the copyright in their
  work and license it only under the AGPL-3.0 (see
  [CONTRIBUTING.md](CONTRIBUTING.md#licensing-of-contributions)). No single
  person or company, including the maintainer, holds the rights needed to take
  the code proprietary.
- **The AGPL cannot be revoked.** Everything already published stays available
  under the AGPL-3.0, and anyone may keep developing it.
- **No feature paywall, no license keys.** There will be no "open core" with
  paid extras, no license key requirement, and no different terms for
  businesses.

---

**AI-assisted PCB design for KiCAD 10.** KopperDigger is a native KiCAD plugin — a single
Rust binary — that lets Claude and other AI assistants design schematics and PCBs
through the [Model Context Protocol](https://modelcontextprotocol.io) (MCP).

**232 tools across 22 on-demand toolsets.** Schematic capture, PCB layout and
routing, ERC/DRC, design-review audits, JLCPCB part search, reference
circuits, and a full manufacturing export pipeline — with bundled skills and agents
that teach Claude KiCAD conventions out of the box.


## Why KopperDigger exists

KopperDigger exists to keep the Konnect source code open. When Konnect moved to a
closed-source, commercial successor, its last free version stayed available under
the AGPL-3.0. KopperDigger picks up that code so that it can keep being developed,
fixed and extended as open source, independently of Konnect, and stay that way
(see [Open source, forever](#open-source-forever)).

The design itself is Konnect's work. KopperDigger inherits it unchanged and builds
on it.

## Where the architecture comes from

Konnect, created by [mixelpixx](https://github.com/mixelpixx),
[neusse](https://github.com/neusse) and its contributors, is the successor to
[KiCAD-MCP-Server](https://github.com/mixelpixx/KiCAD-MCP-Server), a
Python/TypeScript project that proved AI-driven PCB design works and, in the
process, showed exactly where that architecture runs out of road. Konnect was
built to fix those specific problems, and KopperDigger keeps those solutions:

**The call path was too long.** In the original server, a single tool call travels
through TypeScript, schema validation, a spawned Python subprocess, JSON over
stdin/stdout, a command router, and finally SWIG-generated C++ proxy objects before
anything touches your board. That's four language and serialization boundaries, each
with its own failure modes — subprocess lifecycle management, stdout parsing that
filters out warnings KiCAD leaks into the stream, chunked-JSON reassembly. In
Konnect, and so in KopperDigger, a tool call is a function call. One process, one language, no plumbing.

**The dependency surface was enormous.** Running the original means carrying Node.js
and its npm tree, Python and its pip packages, wxPython, kicad-skip, and KiCAD's
SWIG bindings — two package ecosystems plus a binding layer, every one of them a
moving target that can break an install. Konnect, and KopperDigger with it, is a single static binary —
20–25 MB depending on platform, a ~9 MB download. There is nothing to install
alongside it and nothing to version-match.

**SWIG is a dead end.** The original's PCB backend depends on KiCAD's SWIG Python
bindings, which KiCAD is deprecating in favor of its IPC API. SWIG also carried
real operational scars: a zone-fill call that can segfault the backend, proxy-object
comparison bugs, and a fallback path that can silently swap backends mid-session.
Konnect talks to KiCAD 10 through the official IPC API (protobuf over NNG) — the
interface KiCAD is investing in — with real-time board edits that integrate with
KiCAD's own undo/redo.

**Schematic edits should not corrupt files.** Konnect edits `.kicad_sch` files
through its own S-expression engine with atomic writes (write, fsync, rename), UUID
preservation, and round-trip tests — no third-party schematic library with known
gaps, no text-manipulation workarounds.

**Context economy is a feature.** Exposing all 232 tools to an LLM costs roughly 23K
tokens of context on every listing. Konnect's router loads a starter kit (~2K
tokens) and lets the model pull in toolsets on demand — plus built-in observability
(`get_recent_calls`, `server_stats`, JSONL call logs) so the model can diagnose its
own tool failures.

The result is smaller, faster to install, aligned with where KiCAD is going, and
built for production use rather than experimentation. The original project remains
open, maintained, and useful — see [the comparison below](#relationship-to-kicad-mcp-server).

## What it does

Instead of describing changes and applying them by hand, the AI works your project
directly:

- **Place and wire schematic components** — add resistors, ICs, connectors; wire them
  together by pin name
- **Lay out the PCB** — place, move, rotate, and route footprints in real time via
  KiCAD's IPC API, with full undo/redo integration
- **Run design checks** — ERC, DRC, connectivity validation, decoupling audits,
  power-rail review, BOM health checks
- **Export production files** — Gerbers, drill, BOM, pick-and-place, 3D models, PDF
- **Search JLCPCB parts** — find in-stock components in a local 2.5M-part catalog and
  suggest alternatives
- **Start from reference circuits** — USB-C, LDO, buck converter, STM32, I2C, LED
  templates with verified component values
- **Watch it happen** — a live schematic viewer auto-refreshes as the AI edits

The full tool catalog is documented in [tool-directory.md](tool-directory.md).

## How it works

| Layer | Mechanism |
|-------|-----------|
| Schematic editing | Direct `.kicad_sch` S-expression editing with atomic writes (no KiCAD required) |
| PCB editing | KiCad 10 IPC API (NNG + protobuf) — real-time and undo-aware; single-footprint placement has a safe headless fallback |
| Specctra routing | Revision-bound Rust DSN export, local Freerouting MCP routing, and strict one-transaction SES import; an authenticated KiCad 10 native-export bridge is explicit opt-in |
| Exports & checks | `kicad-cli` subprocess (Gerber, PDF, ERC, DRC, …) |
| Transport | MCP JSON-RPC over stdio (default), or Streamable HTTP (`transport = "http"` / `"both"`) |

Explore the request path and safety boundaries in the
[interactive architecture diagrams](docs/ARCHITECTURE_DIAGRAMS.md). They are
published from a standalone documentation repository and add no dependencies to
KopperDigger.

## Installation

### From the KiCAD Plugin Manager (recommended)

KopperDigger has its own PCM repository, so KiCAD installs and updates it like
any other add-on:

1. **Coming from Konnect?** Uninstall the old **Konnect** package
   (`com.github.mixelpixx.konnect`) in the Plugin and Content Manager first.
   KopperDigger uses its own package identifier, so KiCAD would otherwise keep
   both plugins installed and show two server actions.
2. Open KiCAD 10 → **Plugin and Content Manager** → **Manage…** (next to the
   repository list) → **+** and add

   ```
   https://the78mole.github.io/KiCAD-Mole-Library/repository.json
   ```
   This combined repository lists all of the78mole's KiCAD plugins
   (KopperDigger, DiggerRouter) under one URL. If you only want KopperDigger,
   `https://the78mole.github.io/KopperDigger/repository.json` still works and
   carries the same packages.
3. Select the **the78mole KiCad Plugins** repository (or **KopperDigger** for
   the single-plugin URL), pick **KopperDigger** under
   *Plugins*, click **Install**, then **Apply Pending Changes**
4. Restart KiCAD. This is needed once after installing: on macOS and Linux the
   KopperDigger IPC toolbar action only points at the right server binary after
   that restart (the settings dialog works right away).

Updates then show up in the same dialog. The package carries the server for
Windows, macOS (universal: Apple Silicon and Intel) and Linux x86_64; the plugin
picks the right one.

**Offline / single platform:** every [release](https://github.com/the78mole/KopperDigger/releases)
also has `kidig-mcp-pcm-v<version>.zip` (all platforms) and smaller
`kidig-mcp-pcm-v<version>-windows.zip`, `-macos.zip`, `-linux.zip` packages.
Use **Install from File** in the Plugin and Content Manager with any of them.
(The other archives are standalone server binaries.)

Verify: open the **PCB Editor** → **Tools → External Plugins** → you should see
**KopperDigger**.

For KiCad 10, the KopperDigger settings dialog also offers an optional **native
Specctra bridge**. When enabled, `export_specctra_dsn` can ask the active PCB
Editor to generate its native DSN while KopperDigger still binds the export to the
exact IPC snapshot and creates the strict reverse manifest used during SES
import. The bridge is local-only, authenticated, disabled by default, and not
the KiCad 11 integration path. KopperDigger uses its Rust exporter by default;
`native_bridge_mode: "prefer"` enables fallback to Rust when the bridge is
unavailable, while `"require"` refuses instead.

For end-to-end autorouting, run `check_freerouting`, then
`export_specctra_dsn` → `route_specctra_dsn` →
`plan_specctra_ses_import` / `apply_specctra_ses`. Readiness reports engine
discovery, native-MCP compatibility, and complete bridge availability
separately. The owned Java child is loopback-only and is reaped on success,
failure, timeout, or cancellation. The first supported profile preserves fixed
straight tracks and through vias; unlocked routing, arcs, zones, and unsupported
geometry are rejected before mutation.

### Build from source

```bash
# protoc is required (protobuf code generation), and cmake (the nng crate
# compiles the NNG C library with it).
# Windows: choco install protoc cmake
# macOS:   brew install protobuf cmake
# Linux:   apt install protobuf-compiler cmake
cargo build --release -p kidig-mcp
```

### Install guidance for your AI client

KopperDigger bundles shared KiCad skills for Claude and Codex. Select the client when
installing, checking, or removing that guidance:

```bash
# Existing behavior remains the default: Claude skills, agents, and hooks
kidig-mcp init

# Codex installs only the shared skills under ~/.agents/skills
kidig-mcp init --client codex
kidig-mcp status --client codex
kidig-mcp uninstall --client codex
```

MCP server startup never installs or restores guidance. Run `kidig-mcp init`
explicitly when you want those files installed; after `kidig-mcp uninstall`,
starting the server leaves them removed.

Guidance written by an older `kidig-mcp init` is not updated by upgrading the
binary. `kidig-mcp status` compares every installed skill, agent, and hook with
the bundle in the binary you run and marks each `current`, `different`, or
`missing`. The server makes the same check once for each installed version:
the first start after `kidig-mcp init` compares the files, records
the result in `~/.kidig-mcp`, and adds a one-line notice to its `initialize`
instructions if guidance is out of sync. Later starts reuse that record, so
guidance you chose to keep is not reported again. `get_installation_info`
shows the result. Re-run `kidig-mcp init` to update it.
It overwrites differing files, so keep a copy of any file you edited. `--client` remains accepted in server
commands for compatibility. For example, register a standalone binary with the
Codex CLI using:

```bash
codex mcp add kidig-mcp -- /path/to/kidig-mcp --client codex
```

Claude remains the default when `--client` is omitted. The installer tracks the
two clients independently, and a Codex install does not create or modify
`~/.claude`.

`--help` on any subcommand prints that subcommand's usage and writes nothing —
`kidig-mcp init --help` describes the installer rather than running it. An
argument KopperDigger does not recognise is an error rather than being ignored, so a
typo such as `--cleint codex` stops instead of quietly installing for the
default client.

To verify which KopperDigger process an MCP client is actually using, call the
always-visible `get_installation_info` tool. It reports the serving build,
executable path, verified installation source when one can be proven, KiCad
CLI and IPC detection, and restart guidance. A missing build commit or an
`unknown` installation source means the available evidence was insufficient;
it is not silently guessed from a directory name.

### macOS

The [Releases](https://github.com/the78mole/KopperDigger/releases) page ships
standalone server binaries for both Apple Silicon (`aarch64-apple-darwin`) and
Intel (`x86_64-apple-darwin`). They are not yet code-signed, so if you download
one through a browser, clear the quarantine flag before first launch:

```bash
tar xzf kidig-mcp-v*-aarch64-apple-darwin.tar.gz
xattr -d com.apple.quarantine ./kidig-mcp   # only needed for browser downloads
./kidig-mcp --help
```

Or build from source as above (verified on Apple Silicon; the same
`target/release/kidig-mcp` binary is the MCP server).

KiCad on macOS keeps its tools inside the app bundle and they are not on
`PATH`, so point KopperDigger at them in `~/Library/Application Support/kidig-mcp/config.toml`:

```toml
kicad_cli = "/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli"
kicad_binary = "/Applications/KiCad/KiCad.app/Contents/MacOS/kicad"
# KiCad 10's IPC socket on macOS (enable it in KiCad:
# Preferences → Plugins → "Enable KiCad API")
ipc_address = "ipc:///tmp/kicad/api.sock"
```

Claude Desktop's config lives at
`~/Library/Application Support/Claude/claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "kidig-mcp": {
      "command": "/path/to/kidig-mcp"
    }
  }
}
```

For Claude Code, put the same snippet in a `.mcp.json` in your project root.

The macOS PCM package (`kidig-mcp-pcm-v<version>-macos.zip`) bundles a universal
server binary, so one download covers Apple Silicon and Intel. The schematic
viewer compiles and launches on macOS (Tauri 2 uses the system WKWebView —
WebView2 is only a Windows requirement) but hasn't had the same mileage as
the Windows build yet.

## Setup with Claude Desktop

After a PCM install, the server binary lives in your KiCAD documents folder. The
KopperDigger settings dialog (PCB Editor toolbar button) shows the exact path
under **Server binary** with a **Copy** button. On Windows it is:

```
C:\Users\<YOU>\Documents\KiCad\10.0\3rdparty\plugins\com_github_the78mole_kidig-mcp\bin\windows\kidig-mcp.exe
```

(`bin\kidig-mcp.exe` without `windows\` if you installed a single-platform zip.)

Edit `%APPDATA%\Claude\claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "kidig-mcp": {
      "command": "C:\\Users\\<YOU>\\Documents\\KiCad\\10.0\\3rdparty\\plugins\\com_github_the78mole_kidig-mcp\\bin\\windows\\kidig-mcp.exe"
    }
  }
}
```

Restart Claude Desktop and the KopperDigger tools appear. For Claude Code, drop the same
snippet into a `.mcp.json` in your project root (see [examples/](examples/)).

## Schematic viewer

A standalone viewer that auto-refreshes as the schematic file changes:

```bash
schematic-viewer.exe path\to\your\root_schematic.kicad_sch
```

Point it at the root sheet of a hierarchical design and every sub-sheet is rendered
too, with a depth-indented sheet selector in the toolbar. Edits saved from KiCAD (or
made by the AI through the schematic tools) re-render only the sheets that changed
and refresh the view live — rendering runs against temp-folder snapshots, so the
viewer never blocks KiCAD from saving. Pan with click-drag, zoom with the wheel,
`0` to fit, `R` to refresh, drag-and-drop to open a different file. Also launchable
by the AI via the `open_schematic_viewer` tool.

Needs the WebView2 runtime (pre-installed on Windows 10/11) and a KiCAD install for
`kicad-cli` (auto-discovered, or pass `--kicad-cli <path>`). Built separately from
the main workspace — see [DEV.md](DEV.md) for build steps.

## Requirements

- KiCAD 10 (Windows is the most-tested platform; macOS works from the release
  binaries or a source build — see the [macOS section](#macos) above. Linux
  compiles and passes tests in CI but hasn't had per-platform QA yet; both are
  tracked on the [roadmap](ROADMAP.md))
- `kicad-cli` (ships with KiCAD — used for exports, ERC, DRC)
- For most PCB tools: KiCAD running with the target board open (IPC API).
  `place_component`, `move_component`, `rotate_component`, and (on KiCAD
  10.0.6+) `flip_component` can safely fall back to a closed board file when
  IPC is unreachable. An older reachable KiCAD makes `flip_component` fail
  closed with `unsupported_capability`; it never edits the file underneath a
  live editor that cannot perform the native flip.

## License

KopperDigger is free software, licensed under the **[GNU AGPL-3.0](LICENSE)** — for
everyone, businesses included. Design boards, ship them, sell them: the boards and
design files you produce are yours.

The AGPL's obligations only start when you distribute KopperDigger or let others use a
modified version over a network; see [LICENSING.md](LICENSING.md) for a plain-language
summary. This fork does not sell commercial licenses: the copyright in the inherited
code belongs to its original authors, so only they could grant terms other than the
AGPL.

## Relationship to KiCAD-MCP-Server

The original [Python/TypeScript project](https://github.com/mixelpixx/KiCAD-MCP-Server)
remains fully open (MIT) and maintained. Konnect rebuilt the architecture it proved
for production, and KopperDigger continues Konnect's last open-source state:

| | KiCAD-MCP-Server | Konnect / KopperDigger |
|---|---|---|
| Runtime | Node.js + Python + SWIG bindings | Single static binary (20–25 MB) |
| Tool call path | TS → subprocess → Python → SWIG C++ | Direct function call |
| PCB backend | SWIG (deprecated by KiCAD) + experimental IPC | KiCAD 10 IPC API |
| Schematic backend | kicad-skip + custom loaders | Native S-expression engine, atomic writes |
| Context cost | Router pattern | Load/unload toolsets + observability |
| Skills / agents | — | 6 skills + 2 agents bundled |
| License | MIT | AGPL-3.0 |

## Troubleshooting

**Plugin doesn't appear in KiCAD** — install via the Plugin and Content Manager (not
manual copy), then restart KiCAD.

**PCB tools return "KiCAD must be running with the board loaded"** — open KiCAD
with that board first; most PCB tools talk to the running PCB editor. Only an
unreachable KiCAD produces that message: if KiCAD is running and the tool
refuses anyway, the error is the tool's own reason for refusing.
`place_component`, `move_component`, `rotate_component`, and (on KiCAD
10.0.6+) `flip_component` can fall back to a closed board file when no KiCAD
process is reachable. An older, reachable KiCAD makes `flip_component` refuse
rather than silently editing the file underneath it.

See [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md) for socket setup, tools
that don't appear after `load_toolset`, and transaction recovery.

**"kicad-cli not found"** — common install paths are auto-detected; set the path
explicitly in the plugin settings dialog, in a `settings.json` beside the binary,
or in a `kidig-mcp.toml` in the working directory. (A file under any other name
works only when passed with `--config`.)

**KiCad from Flathub (Linux)** — the Flatpak keeps its IPC socket under
`~/.var/app/org.kicad.KiCad/cache/tmp/kicad/api.sock` and ships no `kicad-cli`
on the host. KopperDigger detects both: the socket is a discovery candidate, and
`kicad-cli` runs as `flatpak run --command=kicad-cli org.kicad.KiCad` (with the
temp directory shared into the sandbox). Projects must lie somewhere the
Flatpak can see, which by default is your home directory and `/media`.

**Which global library tables are read** — KopperDigger reads the global
`sym-lib-table`, `fp-lib-table` and `kicad_common.json` from KiCad's own
configuration directory, found the way KiCad finds it. On Linux:
`$KICAD_CONFIG_HOME`, else `$XDG_CONFIG_HOME/kicad` (inside the Flatpak this is
`~/.var/app/org.kicad.KiCad/config/kicad`), else the newer of
`~/.var/app/org.kicad.KiCad/config/kicad` (Flatpak KiCad, seen from outside the
sandbox) and `~/.config/kicad`. Below that base the settings version of the
running KiCad is used if present, otherwise the newest of `10.0`, `9.0`,
`8.0`; an old `~/.config/kicad/9.0` never hides a Flatpak `10.0`. Windows
(`%APPDATA%\kicad`) and macOS (`~/Library/Preferences/kicad`) are unchanged.
`get_installation_info` (`kicad_config`) and `list_symbol_libraries` /
`list_footprint_libraries` (`global_table`) report which table was read.

**Libraries vanish after a Flatpak update** — updating Flatpak replaces
`org.kicad.KiCad.Library.*` underneath a running KiCad, whose library links
then point nowhere. KopperDigger reports this as `stale_kicad_libraries`
(and `library_mounts.stale: true` in `get_installation_info`) instead of
"library not found": quit KiCad completely and start it again.

**Plugin server exits right after Start Server** — the dialog now shows the
server's last output. The usual cause with transport `http`/`both` is a busy
port: pick another **HTTP Address** (default `127.0.0.1:3000`) and point your
MCP client at `http://<address>/mcp`.

## Support

- Issues & feature requests: [GitHub Issues](https://github.com/the78mole/KopperDigger/issues)
- Roadmap: [ROADMAP.md](ROADMAP.md)
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md)
