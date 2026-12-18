# Parity and roadmap

[M1](m1.md) covers authored definitions, stable IDs, validation, per-window sessions, command dispatch and Office 2024 appearance. Ctrl+5 in the showcase exercises both libraries. The [M1 Intel measurements](performance.md#m1-verification) cover idle behavior and the original M0 workloads. The next milestone introduces reusable GPUI controls for buttons, groups, tabs and launchers.

Each milestone should include keyboard and UI Automation checks, scalable geometry, localized strings, logical start/end placement, RTL samples, an opaque fallback and an explicit platform boundary wherever relevant.

Use [release measurements on the work laptop's integrated GPU](performance.md) as the primary performance reference. Check the actual rendering adapter for every run. Keep discrete GPU runs as comparisons. A laptop with only integrated graphics must be able to run the default experience without vendor tools or a second GPU.

## Reference inventory

**Use RibbonKit WPF as the primary reference across milestones.** Start with WPF controls, templates, theme roles, automation peers and tests. Follow WPF when the implementations disagree. Consult WinForms for secondary checks or features specific to that port. Document any intentional Rust difference and the reason for it.

The separate Professional Ribbon Custom Control for WPF checkout was inspected read-only at `24998bf` on `codex/feature-parity`. WPF uses RibbonKit.sln and WinForms uses winforms/RibbonKit.WinForms.sln. Use their demos and tests as behavioral references. This is a planning inventory, not a fresh test pass of either .NET product.

| Area | WPF primary reference | WinForms comparison | Rust disposition |
| --- | --- | --- | --- |
| Appearance | ThemeManager, template dictionaries, Crystal and Glass utilities | RibbonBuiltInTheme, renderer palettes, appearance roles | Start with WPF Office 2024 base tokens, dark overrides and per-ribbon accent rules. Keep geometry independent. M0 has a demo palette only. |
| Layout | Classic adaptive tiers, compact/touch density, simplified priorities and temporary expansion | Native metrics, row presets, collapsing and overflow | Measure WPF-style content and padding. Preserve group composition, size sequences and logical insets before adding reduction. |
| Commands | Commands, toggles, splits, launchers, input fields and resizable galleries | Native control and gallery presenters, split state and icon support | Preserve WPF source identity across copies. Check the current binding after click and execute at most once. |
| Context and navigation | QAT, contextual placement, Backstage and More | QAT editing, contextual insertion, Backstage navigation and overflow | Preserve stable command IDs, contextual order, focus restoration and permission behavior. |
| Keyboard and access | KeyTips, UIA peers, localized strings and RTL | Native UIA providers, focus navigation and RTL | M0 probes AccessKit, keyboard, multilingual samples and row mirroring. Design actual ribbon semantics throughout. |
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
| M2 | Buttons, groups, tabs and launchers | Focus, invocation, indicators and names |
| M3 | Adaptive layout, collapsing and scrolling | Measure tiers, determinism, clipping and smooth physical scrolling |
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

Run smaller cross-platform checks before M14 as hosts become available. Animated layout and theme transitions, vector icon animation, high-refresh rendering, unified workspace composition and GPU Glass or Crystal remain research topics. Measure each on integrated graphics and retain a simpler path when necessary.
