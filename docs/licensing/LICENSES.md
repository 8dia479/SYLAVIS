<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# License configuration

SYLAVIS is a fork of Sculta (`wrong-nebula/sculta`). The Sculta source remains under its upstream
GNU GPL version 3 or later terms. The root `LICENSE` is the original Sculta GPL-3.0 text and must
not be removed, replaced, or relicensed. Retain upstream copyright and license notices; mark every
modified upstream file conspicuously as modified when distributed.

New SYLAVIS-authored files must use SPDX identifier `GPL-3.0-or-later` in a language-appropriate
header. For Markdown use an HTML comment, for Rust use `// SPDX-License-Identifier: GPL-3.0-or-later`,
and for JSON use an adjacent license notice/documentation rather than invalid JSON comments.

The root `NOTICE` identifies the fork, upstream project and changes. `THIRD_PARTY_NOTICES.md` and
`dependency-audit.md` record upstream and introduced dependency attribution and review status.
An SPDX identifier is metadata, not a substitute for retaining the full upstream license text.

Do not distribute this combined fork under a non-GPL license unless the relevant Sculta copyright
holders have explicitly granted separate permission. If a future dependency is not GPL-compatible,
stop before adoption and report the conflict; do not attempt to resolve it by changing the project
license.
