# Development and distribution

## Toolchain and dependency choices

The first Windows validation used stable Rust and Cargo 1.100.1, the x86_64-pc-windows-msvc host, edition 2024, resolver 3, rustfmt, Clippy, MSVC 14.51.36231 and SDK 10.0.26100.0. Both the Visual Studio 18 Build Tools and Community installations have the x64 C++ workload. The SDK contains fxc and dxc. CMake 4.5.1 was verified after the initial builds.

The toolchain file follows stable because this checkout has the named stable rustup toolchain and upstream gives no fixed MSRV. Rust 1.100.1 is the tested compiler, not a promised minimum. An exact compiler channel would need a separately provisioned rustup toolchain. Recheck on upgrades and pin the CI compiler before distributing releases.

On 15 December 2026, [the published GPUI version history](https://docs.rs/crate/gpui/latest) listed 0.3.0, released 9 December, after 0.2.2. Both direct GPUI crates are pinned to 0.3.0. Cargo.lock fixes the resolved graph. The downloaded crates identify [upstream revision 531fd5d](https://github.com/zed-industries/gpui/tree/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9) in their Cargo VCS metadata. Use that source snapshot for API questions. Newer release notes and development branches can differ.

- [GPUI starter and examples](https://gpui.rs/docs/) use gpui for views and gpui_platform for the application entry point. The platform dependency includes font-kit, Wayland and X11 for future desktop work. Windows selects its native backend. No Git patches or third-party GPUI fork are in use.
- [Windows setup](https://gpui.rs/docs/platforms/windows/) describes the SDK and shader compiler. If automatic detection fails, use Developer PowerShell and point GPUI_FXC_PATH to the installed SDK's x64 fxc.exe.
- Showcase unit tests enable GPUI test-support through a dev dependency, matching ribbonkit-gpui. Ordinary builds do not enable it.
- The optional visual-tests feature adds the upstream test paths and explicitly uses image 0.25.10 for PNG cropping and encoding. Its additional packages need an initial fetch. The interactive showcase uses the default features.
- [GPUI Kit](https://github.com/longbridge/gpui-kit) brings its own GPUI version, base behavior, styled components, assets, test integration and AccessKit helpers. It is worth evaluating for Studio's property grids or editor shell. For the ribbon, first evaluate renderer, interaction and accessibility without inheriting a second theme or version policy. Check for duplicate GPUI types before adopting Kit.
- For Linux and macOS, follow the upstream platform setup and test on real hosts. The known Windows configuration alone makes no portability claim.

## Redistribution checklist

RibbonKit remains MIT. Preserve its copyright and permission notice. The pinned GPUI family declares Apache-2.0. See [Apache 2.0 section 4](https://www.apache.org/licenses/LICENSE-2.0) and the [upstream license](https://github.com/zed-industries/gpui/blob/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/LICENSE-APACHE).

1. Include the Apache license with distributions containing GPUI. Preserve applicable notices and attributions, reproduce any required NOTICE entries, and mark modified upstream files if any. No upstream files were changed. The cached GPUI packages had matching LICENSE-APACHE files and no root NOTICE file was found.
2. Inventory each shipping target and feature set. For the normal Windows graph, run `cargo tree --locked --target x86_64-pc-windows-msvc -e normal --prefix none -f "{p} | {l}"`. The initial metadata review also found MIT, BSD, Unicode-3.0, Zlib and alternative license expressions. Resolve alternatives and review the actual license files and embedded data before generating a third-party notice bundle.
3. Audit icons, fonts, shaders and other assets separately. M0 embeds one project SVG and uses system fonts. No Office assets, .NET binaries or bundled fonts are needed. This checklist is preliminary, not release clearance.

## Generated files

One Cargo workspace shares target/. Dependency debug info is disabled in dev, local debug info is level 1 and dev incremental compilation is off. Test builds inherit dev settings. This trades some rebuild time for predictable disk use. Do not create separate targets per experiment. Inspect sizes after dependency changes or toolchain upgrades. During M0, the cache, debug and release trees together occupied roughly 3.6 GiB, leaving around 12 GiB on C:.

- Keep Cargo.lock and source assets in version control. Intentional future baselines belong in a reviewed tests/baselines directory.
- Temporary images, benchmark CSVs, recordings and logs belong in artifacts/dpi, measurements, recordings and logs respectively. The built-in runs overwrite fixed names. Keep only reviewed summaries under docs/.
- From the root, preview with `.\scripts\Clean-Generated.ps1`. By default it selects recognized output files older than 14 days in those four directories. Use `-OlderThanDays 0` to preview all matching temporary files. Add `-Apply` only after reviewing the list.
- To reclaim a build profile, stop builds and the showcase first. Preview `.\scripts\Clean-Generated.ps1 -BuildProfile debug` or specify release. This also includes stale artifacts. The optional profile is removed in full regardless of age when applied. The script rejects redirected directories and does not traverse the local registry. A blanket cargo clean would discard this checkout's offline dependency cache.
- Keep captures short and scoped to the showcase. Record build, workload, environment and units. Never store unrelated desktop content or personal paths in tracked captures.
