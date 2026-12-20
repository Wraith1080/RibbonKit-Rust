# Parity and roadmap

[M1](m1.md) verified authored definitions, stable IDs, validation, per-window sessions, command dispatch and Office 2024 appearance. The original Ctrl+5 diagnostic exercised both libraries. The [M1 Intel measurements](performance.md#m1-verification) cover idle behavior and the original M0 workloads.

**[M2-F](m2.md#m2-f-switch-foundations) makes the reusable ribbon the only Foundations page.** Run the showcase and press Ctrl+5. Try Language, RTL, Lock Home and Lock Clipboard. The page combines [fixed layout](m2.md#m2-a-fixed-layout), [the GPUI mount](m2.md#m2-b-gpui-preview), [visual composition](m2.md#m2-c-visual-composition), [input and focus](m2.md#m2-d-input-and-focus) and [accessibility and language](m2.md#m2-e-accessibility-and-language). Track missing Windows structure and offscreen signals, intermittent foreground focus reporting and silent native capture loss before sign-off.

**[M2-G](m2.md#m2-g-measurements-and-review) is committed at `9c9bfe2`.** The [Intel measurements](performance.md#m2-g-measurements) establish 17.74 ms P95 for active ribbon callbacks and 10.26 ms for ribbon resize. Settled idle samples showed zero root renders and all five recovery cycles retained the same cache and handle counts. Track individual long intervals separately from these medians.

**[M3-C](m3.md#m3-c-verification) is ready for owner review.** Try **Ctrl+5 → Adaptive**. Core orders the reductions, the theme library measures alternatives and GPUI fits inline commands to the allocated width on the first frame. The [Intel probes](performance.md#m3-c-fixed-ribbon-check) retain the default fixed sample. The [remaining M3 slices](m3.md#implementation-sequence) cover [two independent scrollers and motion](#m3-scrolling-and-animation), collapsed group flyouts, minimization and [Intel verification](m3.md#intel-performance-review).

Each milestone should include keyboard and UI Automation checks, scalable geometry, localized strings, logical start/end placement, RTL samples, an opaque fallback and an explicit platform boundary wherever relevant.

Use [release measurements on the work laptop's integrated GPU](performance.md) as the primary performance reference. Check the actual rendering adapter for every run. Keep discrete GPU runs as comparisons. A laptop with only integrated graphics must be able to run the default experience without vendor tools or a second GPU.

## Reference inventory

**Use RibbonKit WPF as the primary reference across milestones.** Start with WPF controls, templates, theme roles, automation peers and tests. Follow WPF when the implementations disagree. Consult WinForms for secondary checks or features specific to that port. Document any intentional Rust difference and the reason for it.

The separate Professional Ribbon Custom Control for WPF checkout was inspected read-only at `24998bf` on `codex/feature-parity`. WPF uses RibbonKit.sln and WinForms uses winforms/RibbonKit.WinForms.sln. Use their demos and tests as behavioral references. This is a planning inventory, not a fresh test pass of either .NET product.

| Area | WPF primary reference | WinForms comparison | Rust disposition |
| --- | --- | --- | --- |
| Appearance | ThemeManager, template dictionaries, Crystal and Glass utilities | RibbonBuiltInTheme, renderer palettes, appearance roles | M1 resolves Office 2024 light, dark and accent roles. M2 adds template metrics, keyboard focus and indicator roles for the opaque controls. |
| Layout | Classic adaptive tiers, compact/touch density, simplified priorities and temporary expansion | Native metrics, row presets, collapsing and overflow | M3-A follows WPF's panel order with a fixed constructor default. M3-B measures expanded and collapsed presentations, stable row height and full flyout content. M3-C fits inline commands and scrolls any residual overflow. Openers and flyouts wait for M3-F. |
| Commands | Commands, toggles, splits, launchers, input fields and resizable galleries | Native control and gallery presenters, split state and icon support | Preserve WPF source identity across copies. Check the current binding after click and execute at most once. |
| Context and navigation | QAT, contextual placement, Backstage and More | QAT editing, contextual insertion, Backstage navigation and overflow | Preserve stable command IDs, contextual order, focus restoration and permission behavior. |
| Keyboard and access | KeyTips, UIA peers, localized strings and RTL | Native UIA providers, focus navigation and RTL | M1 verified shared toggles and disabled state on Windows. M2 makes IDs, directional navigation, focus repair and UIA part of the reusable controls. Audit each later surface as it arrives. |
| Window effects | System backdrops, Aero, Glass and Crystal presentations | Mica, Acrylic, Aero and solid rendering | Separate OS backdrops from application effects. Study live refraction independently. |
| Workspaces | Emulated MDI, modal and merge contributions | Native MDI and RibbonMergeSource | Design host-neutral contribution data and deterministic unmerge. No HWND dependency in the model. |
| Customization and tools | Customization, feature availability, visual editing | Runtime permissions, ribbon and standalone merge source editors | Separate user preferences from host policy. Studio should preview contributed tabs and target groups independently. |

Both built-in theme enums identify 2007, 2010, 2013, 2019, 2021, 2024 and 2024 Flat families. WPF also includes Crystal. No separate Office 2016 family was found in those enums. Decide whether 2016 merits a separate design before planning that palette.

Useful reference paths include README.md, docs/02-FEATURES.md, docs/06-MERGE-AND-MODAL-PLAN.md, docs/13-CRYSTAL-PORTABILITY-AND-ORB-PLAN.md, docs/15-SIMPLIFIED-RIBBON-PLAN.md, docs/16-RIBBON-FEATURE-AVAILABILITY-PLAN.md, src/RibbonKit/Theming/ThemeManager.cs, winforms/src/RibbonKit.WinForms/Rendering/RibbonTheme.cs and the WinForms docs on accessibility, appearance color roles, backdrops, designer authoring and localization.

## Proposed sequence

| Milestone | Scope | Review focus |
| --- | --- | --- |
| M0 | GPUI technical proof of concept | Integrated graphics costs, input, platform limits, visual tests and owner decision |
| [M1](m1.md) | Ribbon core and Office 2024 | Identity, session behavior, theme roles, logical metrics and an integrated GPU showcase check |
| [M2](m2.md) | Reusable classic GPUI ribbon, tabs, groups, buttons, toggles and launchers | Fixed Small, Medium and Large presentations, Office 2024, host delivery, keyboard, UIA, RTL, DPI and active Intel costs |
| [M3](m3.md) | Adaptive classic layout, collapsed groups, scrolling and minimization | Reduce groups before scrolling, preserve focus and automation identity in flyouts, verify both scrollers and tab motion on Intel |
| M4 | Split buttons, dropdowns, galleries and inputs | Popup boundaries, dismissal, editing and IME |
| M5 | Simplified mode | Priority, overflow, toggles and temporary expansion |
| M6 | Quick Access Toolbar and contextual tabs | Stable ordering, overflow and icon tint |
| M7 | Backstage and navigation | Focus return, More behavior, actions and pages |
| M8 | Ribbon window chrome and materials | Native caption behavior, system fallbacks and measured effect costs |
| M9 | Remaining Office families | Shared semantics with family-specific geometry and color roles |
| M10 | Workspaces and ribbon merging | Standalone contributions, activation, unmerge and modal behavior |
| M11 | Customization, availability and permissions | Persistence, migrations and consistent policy enforcement |
| M12 | Accessibility, localization and RTL refinement | Audit all surfaces with assistive technology and bidirectional content |
| M13 | RibbonKit Studio | Standalone visual editor, preview and round trips for ribbons and merge sources |
| M14 | Linux and macOS validation | Full input, typography, windowing, rendering and packaging matrix |
| M15 | Release stabilization | Distribution notices, API documentation, migration and regression gates |

### M3 scrolling and animation

[M3-D and M3-E](m3.md#independent-scrollers) give the tab strip and ribbon body independent start and end buttons. Show a direction only while more content is reachable. Support press and hold, RTL, wheel and horizontal touchpad input. Animate discrete scrolls, retarget repeated input from the displayed position and keep direct panning responsive. Preserve immediate keyboard and automation reveal. Respect reduced motion and stop requesting frames at rest.

WPF's `PART_TabScroll` scrolls natural headers. `PART_ContentScroll` scrolls only the residual extent after the live groups panel has tried its [reduction order](m3.md#pure-fit-contract). [M3-F and M3-G](m3.md#collapsed-groups-and-minimization) add full-size group flyouts and the temporary body of a minimized ribbon. The simplified and QAT overflow menus stay in M5 and M6.

[M3-H](m3.md#motion-policy) separately reviews the sliding selection marker, incoming tab content and temporary body. Start with WPF's subtle timings of 180, 130 and 180 ms respectively, alongside the 160 ms scroll comparison. Verify interrupted animations, hit testing, focus and accessible bounds on Intel before choosing Rust timings.

### Longer-term research

Run smaller cross-platform checks before M14 as hosts become available. Animated layout and theme transitions, vector icon animation, high-refresh rendering, unified workspace composition and GPU Glass or Crystal remain research topics. Measure each on integrated graphics and retain a simpler path when necessary.
