# RibbonKit Rust development

- The owner makes Git commits. Leave changes unstaged. Check the repository root, branch and worktree first. Preserve unrelated changes.
- Treat the separate RibbonKit WPF and WinForms checkout as read-only. Use its behavior, screenshots and tests as references. Do not port its rendering workarounds or run builds that write there.
- M0 is a technical evaluation. Wait for the owner's review and agreement on GPUI before starting M1. Keep the showcase usable throughout development.
- Prefer idiomatic Rust, composition and explicit data flow. Keep models and algorithms independent of GPUI. Isolate OS integrations. Add crates when a real boundary exists. Avoid unsafe Rust and prefer public upstream APIs. Document the cost and alternatives before considering a fork.
- Keep palettes and metrics out of interaction logic. Design for logical pixels, per-monitor scaling, localization, bidirectional text, keyboard navigation and accessibility from the first control. Provide an opaque fallback. Request animation frames only during active work.
- Track Cargo.lock. Review changes to direct and transitive dependencies, licenses, features and the supported toolchain together. Use one workspace target directory.
- Read README.md and docs/m0.md. In PowerShell, run `.\scripts\Use-Workspace.ps1` from the root to reuse the local cache. Use `--offline --locked` when packages are present. Never commit an absolute local cache or SDK path.
- Run formatting, Clippy with warnings denied, targeted unit tests and appropriate debug and release builds. Validate the actual debug app too. GPUI checks some style errors only with debug assertions. Use the optional capture path for visual changes and inspect the relevant images. Record the exact checks, environment and gaps. A simulated DPI capture cannot establish per-monitor behavior.
- Keep generated files in ignored target/ or artifacts/. Review cleanup with scripts/Clean-Generated.ps1 before applying it. Preserve source assets, intentional baselines and useful dependency caches.
- Update the roadmap, parity notes and measurements when decisions or evidence change. Distinguish source inspection, measurements and manual observations.
