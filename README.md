# RibbonKit Rust

The workspace contains a framework-independent ribbon model, an Office 2024 theme library, a reusable GPUI view and a Windows-first showcase. RibbonKit WPF is the primary reference for the Rust port. All four packages are unpublished.

## Author a ribbon

The [core library](crates/ribbonkit-core/src/lib.rs) defines commands, fields, tabs, groups, placements and group launchers. Use `RibbonDraft::validate` to check an edit or `RibbonDraft::build` to validate and create an immutable definition. The [consumer tests](crates/ribbonkit-core/tests/authoring.rs) show how two placements of Bold share a command while keeping different icons and sizes.

Share an `Arc<RibbonDefinition>` across windows and create one [RibbonSession](crates/ribbonkit-core/src/session.rs) per window. Use `apply` to update several flags together and `dispatch` to process user input. Deliver any returned activation to your `CommandHost` even when `changed` is false. A click can run a command without changing the ribbon. The [session tests](crates/ribbonkit-core/tests/session.rs) show how to replace or cancel a binding during a click.

For field-backed controls, use `RibbonDraft.fields` and bind placements by `FieldId`. The [field examples](fixtures/fields.rs) show shared text, a three-state check and choices identified by `ItemId`. Read committed values with `value` or `placement_value`. Use `apply_values` for atomic host writes.

Use `Placement::check_box` for a Toggle command, `Placement::three_state` for a ThreeState field or `Placement::radio_set` for a Choice field. Read `RibbonSession::check_state` or `selected_item`. Set `separator_before` for a divider at the start of a new column. RibbonKit suppresses a leading divider. Text boxes, combo boxes and galleries still report unsupported layout when visible.

Groups default to fixed sizing. To author alternatives, set `Group.reduction` and `Placement.reduced_sizes`. Keep the full size in `Placement.size`. See [M3-A authoring and literal migration](docs/m3.md#authoring-api) and the [portable solver](crates/ribbonkit-core/src/reduction.rs) for examples with supplied widths.

Use `Placement::new` for buttons, `Placement::drop_down` for a menu opener and `Placement::split` for a primary command with its own menu. The [core examples](crates/ribbonkit-core/tests/menus.rs) cover shared commands and independent arrow availability. The [geometry examples](crates/ribbonkit-themes/tests/menus.rs) show how to measure the parts and position a menu. GPUI supports up to four menu levels including the root. Use `MenuRow::branch` for submenus and `MenuEntry::Section` for a noninteractive heading. Set `MenuRow.help` for a description and `large_icon` for a rich row.

Use `Placement::split_with_layout(id, command, menu, SplitLayout::Vertical)` to put a Large primary icon above its caption and arrow. Medium, Small and missing-icon presentations use the horizontal arrangement. The primary follows `CommandKind`. Use `Update::Enabled(Target::Placement(id), false)` to disable both halves and close the menu. Disabling only the primary command leaves its menu available. Use `RibbonResources::split_arrow_name` for a localized arrow name. `focused_target` identifies the placement and `focused_split_part` distinguishes its two buttons.

Use [Ribbon::open_menu](crates/ribbonkit-gpui/src/menu.rs) for a mounted dropdown, split or branch in an open menu. `open_menu_id()` identifies the root. `menu_path()` lists the open owners from root to leaf. `close_menu` dismisses the chain and returns owned focus to the ribbon opener. The view rechecks the anchor at prepaint. `activate_placement` targets the split primary and rejects pure openers and closed menu rows. Use a row's placement ID to focus or invoke it while open. An action closes its original menu, group and temporary body after delivery. A toggle stays open.

Set a row's `MenuSlot` key and logical size, then register a `MenuFace::Swatches` or `MenuFace::Icon` with `RibbonResources::menu_slot`. RibbonKit owns the row's input and accessible name. Include any information carried by the preview in the label or help. Unresolved slots leave the text available without a gap. See the [Paste sample](apps/showcase/src/foundation/mount.rs) and [resource registration](apps/showcase/src/foundation/languages.rs).

## Measure a fixed ribbon

`Group::new` uses `GroupLayout::Row` for a horizontal row. Set `group.layout = GroupLayout::Columns` to give each Large command a separate column and stack consecutive Medium and Small commands in authored order. Each stack holds up to three visible commands. Compact also wraps when the next item would exceed the available height.

Implement [Measure](crates/ribbonkit-themes/src/layout.rs) with the host's text shaper and icon availability. Call `theme.metrics().layout(&session, &mut measurer)?` to obtain natural sizes and logical rectangles for the visible headers and selected groups. On resize use `theme.metrics().frame(&plan, width)` to recalculate viewports. Use `rect.left(direction, width)` to mirror coordinates at the host boundary. The [layout tests](crates/ribbonkit-themes/tests/layout.rs) demonstrate both densities with deterministic text extents.

## Measure an adaptive ribbon

Use `theme.metrics().measure_classic(&session, &mut measurer)?` to measure the selected tab's alternatives once. Call `measured.arrange(width, &mut tiers)?` with the full logical width and a reusable `Vec<GroupTier>`. Iterate `layout.groups()` to read the chosen sizes and rectangles. Use `measure_classic_inline` for a host that can resize commands but cannot open a collapsed group. See the [measurement contract](docs/m3.md#measure-once-arrange-many-times) and [consumer tests](crates/ribbonkit-themes/tests/classic.rs).

The GPUI ribbon fits adaptive tabs to the width their parent gives them. `Collapse` can replace a group with one named button. `ResizeThenCollapse` tries smaller inline sizes first. Set `Group.collapsed_icon` to an optional asset key registered with `RibbonResources::icon`. Fixed definitions keep their original layout. See [live fitting](docs/m3.md#gpui-width-and-lifetime-proof) and the [public GPUI tests](crates/ribbonkit-gpui/tests/consumer.rs).

Use [Ribbon::open_group](crates/ribbonkit-gpui/src/flyout.rs) on an enabled collapsed group after layout. `open_group_id()` identifies the active group and `close_group` dismisses it. The full commands and launcher use the same session, IDs and activation sink. `focus_placement` and `activate_placement` return false for children of a closed group or a closed minimized body. Address a command directly in the host for an application shortcut.

Enable the [minimize toggle and header double-click](crates/ribbonkit-gpui/src/minimized.rs) with `RibbonOptions::minimizable(true)` or `Ribbon::set_minimizable`. Both gestures default to off. A host can always call `set_minimized` and read `is_minimized()`. Only a persistent change emits `MinimizedChanged`. While minimized, `select_tab` changes selection without opening the panel. Use `open_temporary_body`, `is_temporary_body_open()` and `close_temporary_body` for the temporary panel. Localize both actions with `RibbonResources::minimize_names`.

## Mount the GPUI ribbon

The [independent editor example](crates/ribbonkit-gpui/tests/consumer.rs) builds a definition, creates one `Entity<Ribbon>` per window and mounts it with `.child(self.ribbon.clone())`. Supply a stable instance key and accessible name through `RibbonOptions::try_new`. Provide translations and application SVG paths in `RibbonResources`. The view owns its session. Query it with `session()` and make host writes through `apply`. Use a weak editor handle in the activation callback and deliver each activation once. See [M2-D input and focus](docs/m2.md#m2-d-input-and-focus) for host shortcuts and capture limitations.

For user edits, call `Ribbon::propose_value` with a weak ribbon handle from outside the ribbon update. Valid input is accepted by default. Use `set_value_policy` to validate or canonicalize it synchronously. Subscribe to `ribbonkit_core::ValueChanged` for accepted changes. Host writes, repeated values and obsolete replies issue no change event or command. See the [host transaction tests](crates/ribbonkit-gpui/tests/fields.rs).

Pass the language tag to `RibbonResources::new`. Use `tab_list_name` for the strip, `text` for label keys and `accessible_name` for an explicit spoken name. Call `set_resources` and `set_name` on a live mount to change language. Set the layout direction independently. See the [host catalogs](apps/showcase/src/foundation/languages.rs) and [M2-E Windows checks](docs/m2.md#m2-e-accessibility-and-language).

## Resolve Office 2024 appearance

Keep one [Office2024](crates/ribbonkit-themes/src/lib.rs) settings value per ribbon. Call `resolve()` when the mode, accent, title coloring or density changes. The result provides [color roles and button layers](crates/ribbonkit-themes/src/colors.rs) and [logical measurements](crates/ribbonkit-themes/src/metrics.rs). Leave the accent at `None` for WPF's automatic selection colors. An explicit RGB value also overrides the selected tab text in dark mode.

Run both library test suites from the repository root without building GPUI. Add `--offline` with a populated Cargo cache.

```powershell
.\scripts\Use-Workspace.ps1
cargo test --locked -p ribbonkit-core -p ribbonkit-themes
```

## Run the showcase on Windows

Use stable MSVC Rust with rustfmt and Clippy, Desktop development with C++ and a Windows 10 or 11 SDK including the x64 `fxc.exe` shader compiler for release builds. We target laptops with integrated graphics and a Direct3D 11 driver. A discrete GPU, CMake, LLVM and PresentMon are optional for this app.

Run these commands in PowerShell at the repository root.

```powershell
.\scripts\Use-Workspace.ps1
cargo run --locked -p showcase
cargo run --locked --release -p showcase
```

Close the first window before running the next command. Add `--offline` to Cargo commands on a populated cache. For a first download on x64 Windows with network access use `cargo fetch --locked --target x86_64-pc-windows-msvc`. GPUI arrives through Cargo. No global installation is needed.

The session helper finds Rust in the default rustup location and reuses an existing local registry under `target/cargo-home` unless you already set CARGO_HOME. Fresh clones use Cargo's regular cache. In a shell without script support, this checkout can use the following instead.

```powershell
$env:Path = "$HOME\.cargo\bin;$env:Path"
$env:CARGO_HOME = "$PWD\target\cargo-home"
cargo run --offline --locked --release -p showcase
```

## Explore

| Page or shortcut | What to try |
| --- | --- |
| Ctrl+1 · Motion & layers | Ctrl+R plays or reverses the 900 ms transition. The last panel reports render intervals. |
| Ctrl+2 · Scrolling | Scroll horizontally, vertically or diagonally over the grid. Watch the input units and use Reset position. |
| Ctrl+3 · Typography | Compare scripts, font fallback and baseline measurements. Mirror the sample rows. |
| Ctrl+4 · Window & effects | Choose a backdrop. Try Escape, a second click, outside click and switching windows. The OS controls the final material. |
| Ctrl+5 · Foundations | Try both Bold placements, Paste and the Font launcher. Compare host writes, Office 2024 settings, RTL and live language changes. |
| Ctrl+D | Switch between the showcase light and dark palettes. |
| Tab / Shift+Tab / Enter / Space | Traverse and activate controls. Focus cycles inside the open backdrop list. |
| `cargo run --locked -p showcase -- --native` | Compare system chrome with the default custom Windows caption. |
| `cargo run --offline --locked -p showcase -- --popup-proof` | [M4-A diagnostic](docs/m4.md#m4-a-results). Open Home → Layout on either ribbon. Use the arrow beside Show guides on the left or Apply layout on the right, then More options. Escape returns one level. |

## Try the ribbon

Run the showcase from the repository root and press **Ctrl+5**. [Foundations](apps/showcase/src/foundation/mount.rs) creates the reusable ribbon on first visit and retains it when you change pages. The former preview flag has been removed.

Choose **Controls** in the bottom bar to enable adaptive layout and select the Controls tab. **Select** has a heading, disabled command and separator. **Select section** has 40 commands. Try Up to start at the end, Home and End to reveal rows, and Escape to return one level. Cycle **Width** to **Collapsed** to try the same menus in the Selection group. Minimize the ribbon and click the Controls tab to try the temporary body. The focused Windows check is `.\scripts\Test-Foundation.ps1 -Menus`. The optional `--capture-menu` scene uses the `visual-tests` feature.

On **Controls**, try **Paste** and **Gridlines** using the top icon for the command and the lower half for its menu. The two **Show guides** buttons and checkbox share a toggle. **Disable Guides** disables both halves and the shared toggle. Turn it off again to reopen the menu. With keyboard focus on the primary, Enter or Space runs it and F4 or Alt+Down opens the menu. The Windows check is `.\scripts\Test-Foundation.ps1 -Splits`. Use `--capture-split` with `visual-tests` for the light and dark Compact and Touch scenes.

In **Options**, click **Mixed selection** to cycle through all three states. Tab to **Line spacing** and try the arrow keys. The disabled middle option is skipped. To test the same controls in a flyout, choose **Width → Collapsed** and open **Options**. The [M4-H checks](docs/m4.md#m4-h-results) use `-Options` and `--capture-options`.

Open **Paste → Special → Format** to compare rich descriptions, color samples and the text-only fallback. Right enters a branch and Left returns. RTL reverses those keys. Escape closes one level. Try **As picture** to replace the current branch. The [M4-F checks](docs/m4.md#m4-f-results) use `-Branches` and `--capture-branches`.

```powershell
.\scripts\Use-Workspace.ps1
cargo run --offline --locked
```

Run the helper once in each new PowerShell session from the repository root. In this checkout it selects the populated workspace cache when `CARGO_HOME` is unset. If the selected cache is incomplete, run `cargo fetch --locked --target x86_64-pc-windows-msvc` in that same session before using `--offline`.

Try the small Bold icon in Favorites, the larger Bold in Font and the launcher beside the Font caption. Compare the Large Format painter with the stacked Cut, Copy and Paste buttons in Clipboard. The View tab's launcher records a click with no command execution. Switching pages preserves the session.

On Home, choose **Adaptive** and click **Width** three times to reach **Collapsed**. Open **Font** and toggle Bold twice. Its copy in Favorites updates each time. Escape returns to the opener. Open **Clipboard** and try Copy, then reopen it and try the launcher. Both dismiss the flyout. Only Copy executes a command.

Double-click **Home** or click the up chevron at the end of the tab strip to minimize. Click **Home** once to reopen it over the editor. Open **Font**, toggle Bold and press Escape twice. The first Escape closes Font and the second closes the temporary body. Press Down to enter again. Copy and the Clipboard launcher each dismiss both panels. Double-click **Home** again to restore the dock.

Enter, Space or Down enters at the first eligible command. Up enters at the last. Tab and Shift+Tab cycle within the flyout. Try arrow keys, Home and End, then widen the editor while a command has focus. **Inline only** restores the earlier resize and scroll example. **Inspect** shows viewport and extent, group tiers (F, I, S, C for Full, Intermediate, Smallest and Collapsed), offsets and clicks. Click again to refresh. Toggle **Adaptive** off to return to the fixed sample.

Choose **Adaptive → Narrow** to constrain the ribbon to 224 logical pixels and overflow both rows. Click or hold a chevron on the tab strip, then do the same in the ribbon body. Only that row moves. Try the wheel, Shift-wheel or horizontal pan, then use the keyboard to reveal a command. Switch on **RTL** and **Touch** together. Switching tabs resets the body to its logical start.

The [scroll buttons](docs/m3.md#independent-scrollers) appear automatically on fixed and adaptive ribbons. They stay out of the Tab sequence. Use `RibbonResources::scroll_name` with `ScrollAction::{StripStart, StripEnd, BodyStart, BodyEnd, FlyoutStart, FlyoutEnd}` for translated automation names. Start is on the right in RTL. Each button supports Invoke and eligible commands and tabs support ScrollIntoView.

[Scroll motion](docs/m3.md#m3-e-implementation) lasts 160 ms for a button or wheel step. Reverse during a glide, then try **Reduce motion** for immediate steps. Direct pixel input and focus reveal always move immediately. **Inspect** shows the current offsets and any pending destination. Hosts can opt out through `RibbonOptions::reduce_motion(true)` at construction or `Ribbon::set_reduce_motion` at runtime. GPUI's application preference also disables animation.

Try [tab and temporary body motion](docs/m3.md#m3-h-implementation) in **Adaptive** with **Width · Auto**. Switch quickly between Home, Page layout and Insert. The underline changes position and width, and only incoming commands move inside the card. Double-click Home to minimize, click Home once, press Escape and immediately reopen it. **Reduce motion** makes all three transitions instant. A host that changes the ribbon's width on selection, as **Width · Full** does, also gets an immediate tab change when the strip moves.

Focus **Home** and use Left or Right to change tabs. Press Down to enter the commands. Arrows follow the displayed columns, including in RTL. Home and End move to the first and last eligible control in the current group. From the large Bold button, press Down to reach the Font launcher. Hold Space and press Escape before releasing Space to cancel. Press Escape again to return to the tab strip. Tab and Shift+Tab continue through the surrounding app.

On **Ctrl+5**, click either Bold button. Both buttons change together and the execution count increases once. Use **Check Bold** or **Disable Bold** to change the command from the host without executing it. Paste and the Font launcher record actions without touching the clipboard or opening a dialog.

Choose **Hide Home** to force selection to View. **Show Home** restores the tab, then selecting Home brings the controls back. Try **RTL**, **Touch**, **Teal accent**, **Color title** and **Ctrl+D** to check that the command state survives. Color title changes only the title band.

Press **Language · EN** repeatedly to cycle through Indonesian, Arabic, Hebrew, mixed scripts and English. Turn on **RTL** separately to mirror the controls. **Lock Clipboard** disables the group. **Lock Home** disables the entire tab while preserving its selection and checked state.

## Verify

```powershell
.\scripts\Use-Workspace.ps1
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace
cargo test --locked --workspace --release
cargo build --locked --workspace
cargo build --locked --workspace --release
cargo run --locked -p showcase --features visual-tests -- --capture
```

The last command exercises Windows D3D11 readback in a hidden window. It overwrites twelve PNGs in `artifacts/dpi`. Inspect motion, typography and the popup at four simulated scales. Running Cargo with different features replaces the top-level debug executable. Build the normal profile again before benchmarking.

Use `cargo run --offline --locked -p showcase --features visual-tests -- --capture-foundation` to check the reusable ribbon. The 99 images under `artifacts/foundation` cover seven fixed and fourteen adaptive scenes at four scales, plus four narrow pointer states and eleven motion frames at 125%. The minimized scenes show light Compact LTR and dark Touch RTL with the temporary panel closed and open, including a nested Clipboard flyout. The motion frames use a controlled clock to check the underline and interrupt a tab change and a temporary close.

On Windows, build the ordinary showcase before running the [Foundations interaction test](scripts/Test-Foundation.ps1). Leave its window visible and untouched. The script opens its own process, sends mouse and key messages to that window and reads both Bold controls through Windows UI Automation. It checks the fixed and inline sequences, then verifies collapsed groups, minimization, focus return, stale providers, dismissal and click counts. Use `-Flyouts` or `-Minimized` to run either set of checks separately. The script closes its test window when finished.

```powershell
.\scripts\Use-Workspace.ps1
cargo build --locked -p showcase
.\scripts\Test-Foundation.ps1 -Profile debug -ExpectedAdapter 'Intel(R) Graphics'
.\scripts\Test-Foundation.ps1 -Motion -Profile debug -ExpectedAdapter 'Intel(R) Graphics'
.\scripts\Test-Foundation.ps1 -Accessibility -Profile debug -ExpectedAdapter 'Intel(R) Graphics'
```

Use `-Profile release` after building with `--release`. Supply `-ExpectedAdapter 'Intel(R) Graphics'` on the reference laptop to check the actual renderer. Add `-Native` to exercise the system caption. Use `-Motion` separately to sample moving command bounds, reverse a dismissal and compare with reduced motion. The separate `-Accessibility` audit opens Foundations, attaches after keyboard navigation, subscribes to Windows events and exercises language and state changes.

Add `-Foreground` to request foreground activation of the test window once at startup. Windows can deny the request. Keep the test app in front to include focus notifications. Check the log for actual focus results and any skipped checks.

## Measure integrated graphics

The Cargo package is still `showcase`. The executable is now `ribbonkit-showcase.exe`. On the work laptop, Windows and GPUI selected different GPUs for identical binaries with different filenames. Check the actual adapter in the sidebar or the `gpu_device` output.

After building release, run the [M1 workloads](docs/performance.md#m1-verification) against the current build with the following command. On other laptops, substitute the exact name of the integrated adapter. Choose a fresh run name each time to preserve earlier results.

```powershell
.\scripts\Measure-Showcase.ps1 -Profile release -ExpectedAdapter 'Intel(R) Graphics' -Workload idle,motion,scroll,resize,foundation -Repeat 3 -RunName review-01
```

Omit `-Workload` to run the original four workloads. The `foundation` workload now mounts the reusable view. For a short diagnostic, set `$env:RIBBONKIT_TRACE_IDLE = '1'` before running `cargo run --release --locked -- --probe=foundation` or `--probe=idle`. Clear it afterward with `Remove-Item Env:RIBBONKIT_TRACE_IDLE`. Each root render during the sample reports changes in pointer position, hover, focus, activation, visibility, window bounds and scale since the previous sample. The trace records no keystrokes or coordinates. It cannot attribute a redraw to a specific process or measure GPU utilization.

### Measure the reusable ribbon

The seven ribbon workloads are opt-in. Build the ordinary release binary first. Each log records its SHA-256, the actual hardware renderer, callback intervals and process samples. Use `-ExpectedHash` when comparing saved builds.

```powershell
.\scripts\Use-Workspace.ps1
cargo build --offline --locked --release
.\scripts\Measure-Showcase.ps1 -Profile release -ExpectedAdapter 'Intel(R) Graphics' -Workload ribbon,ribbon-resize,ribbon-scroll -Repeat 3 -RunName controls-01
.\scripts\Measure-Showcase.ps1 -Profile release -ExpectedAdapter 'Intel(R) Graphics' -Workload ribbon-retention -RunName retention-01
.\scripts\Measure-Showcase.ps1 -Profile release -ExpectedAdapter 'Intel(R) Graphics' -Workload adaptive-resize,ribbon-surfaces -Repeat 3 -RunName adaptive-01
.\scripts\Measure-Showcase.ps1 -Profile release -ExpectedAdapter 'Intel(R) Graphics' -Workload adaptive-retention -RunName adaptive-recovery-01
```

- `ribbon` focuses and activates both Bold placements, activates Paste and the Font launcher, and selects View and Home. Check completed cycles, any partial cycle, handler time and elapsed time to the ribbon render callback. The harness checks actual command counts, selection changes and the resulting toggle and tab state.
- `ribbon-resize` leaves 108 logical pixels on either side of the ribbon to exercise both clipping and fitting while resizing. The sampler checks the sweep and records memory five seconds after restoration.
- `ribbon-scroll` uses the narrow adaptive sample. It presses both rows' chevrons, reverses, interrupts with a pixel pan and reveals distant items. Four animated cycles and two immediate cycles include separate checks for idle renders. Interval percentiles cover the animated portions only.
- `ribbon-retention` runs five interaction, resize and recovery cycles in one process, taking about 100 seconds. `-Repeat` always launches fresh processes.
- `adaptive-resize` changes the editor width inside a fixed window. Three round trips check every measured tier, overflow and identical choices when growing. The warm sweep must reuse existing measurements.
- `ribbon-surfaces` runs three cycles of docked and temporary groups. Each checks two Bold toggles, a launcher, Copy, focus return, interrupted dismissal and tab switching. Only continuous animation periods contribute intervals.
- `adaptive-retention` runs five cycles in one process. Each combines a width sweep, surface actions, Indonesian Touch and English Compact layouts. It checks idle flyout and minimized states, restores Home and samples memory after five seconds.

Keep the window visible and untouched throughout each run. Each `long_interval` entry identifies a gap over 50 ms. Callback intervals, handler time and time to enter the next render measure different parts of the pipeline. See [M2-G measurements](docs/performance.md#m2-g-measurements) for limitations.

## Project notes

- [M0 findings, architecture and manual checks](docs/m0.md)
- [M1 plan for ribbon core and Office 2024](docs/m1.md)
- [M2 controls plan and fixed layout verification](docs/m2.md)
- [M3 plan for adaptive classic ribbons](docs/m3.md)
- [M4 plan for menus, split buttons, galleries and inputs](docs/m4.md)
- [Laptop results and profiling instructions](docs/performance.md)
- [Feature parity and roadmap](docs/roadmap.md)
- [Dependencies, licensing and generated files](docs/development.md)

The repository's [MIT license](LICENSE) covers RibbonKit's own code. Review redistribution requirements before shipping binaries.
