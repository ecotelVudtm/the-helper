# the-helper

Native Windows 10/11 **Water-Droplet Dynamic Island Assistant** built with **Pure Rust**, **Clean Architecture**, and a **Hierarchical Component UI System**, ready for **Microsoft Store (MSIX)** packaging.

## Architecture (Clean Architecture via Cargo Workspace)

Dependency direction strictly points inward (`app` -> `infrastructure` / `ui-components` / `application` -> `ui-core` -> `domain`):

| Crate | Layer | Safety | Responsibility |
| :--- | :--- | :--- | :--- |
| `crates/domain` | Domain | 0 deps, 0 `unsafe` | Geometry, multi-monitor placement, spring physics, album-art tint extraction, bot & capture models |
| `crates/application` | Application | 0 `unsafe` | Pure state reducer, ports (Phase 1 + Phase 2 contracts), effects |
| `crates/ui-core` | UI Core | 0 `unsafe` | Design tokens, `RenderCanvas` + `MockCanvas`, `Component` trait, Base Lv0 components |
| `crates/ui-components` | UI Components | 0 `unsafe` | Strict layered hierarchy (`Lv1 Atoms -> Lv2 Molecules -> Lv3 Views`) |
| `crates/infrastructure` | Infrastructure | Win32 / GPU | Direct3D 11, Direct2D, DirectWrite, DirectComposition, WinRT SMTC multi-session media + seek, Win32 WASAPI volume & live peak meter, clock/battery telemetry, System Tray, Config |
| `crates/app` | Composition Root | Entrypoint | Wires DI and runs the 0% idle CPU `MsgWaitForMultipleObjectsEx` event loop |

## Hierarchical UI Components

- **Tokens (`ui-core::tokens`)**: `ColorTokens`, `GlassMaterial` (adaptive `ThemeTint` + `Liquid` / `Crystal` / `Frosted`), `Spacing`, `Radius`, `TextStyle`.
- **Base Lv0 (`ui-core::base`)**: `Surface`, `DropletShape`, `BoxContainer`, `Stack` (`Row`/`Column`), `Spacer`, `Text`, `MarqueeText`, `Icon`, `Interactive`.
- **Lv1 Atoms (`ui-components::lv1`)**: `DropletShell`, `BotEyes`, `IconButton`, `ProgressSlider`, `AudioVisualizer`, `AlbumArtBadge`, `ResizeHandle`, `ToolChip`.
- **Lv2 Molecules (`ui-components::lv2`)**: `DropletFace`, `TopPillBar`, `IslandHeaderBar`, `IslandMediaDeck`, `IslandUtilityStrip`.
- **Lv3 Views (`ui-components::lv3`)**: `DropletBotView`, `TopPillView`, `ExpandedIslandView`, `ToolDockView`, `BotRootView`.

## Build, Test & MSIX Packaging

```powershell
# Run pure-Rust unit tests (domain, application, ui-core, ui-components)
cargo test --workspace

# Build standalone native Windows binary
cargo build --release -p the-helper

# Verify real Win32 + DirectComposition + Direct3D11/Direct2D pipeline
.\target\release\the-helper.exe --self-test

# Package Microsoft Store MSIX
.\packaging\msix\build-msix.ps1
```

## Roadmap

- **Phase 1 (Current)**: Liquid Glass water-orb Dynamic Island, multi-monitor drag & top-edge pill morph, adaptive song-color tinting from album artwork, WinRT SMTC background media + seek + WASAPI scroll volume HUD + live equalizer, single-click extensible `ToolDock`, System Tray, and MSIX packaging.
- **Phase 2 (Next)**: Lightweight Chrome/Edge MV3 Companion Extension + HTML/CSS & auto-opened Dropdown screenshot scanner + `C:\Users\<User>\.the-helper\captures\` vault + 1-click export (`AI_HANDOFF.md`) into active IDE workspaces.
