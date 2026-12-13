# Cutora Branding

Signature color: **Magenta**.

- Light mode: White `#FFFFFF` background + Magenta `#E6007A` primary.
- Dark mode: Black `#0A0A0B` background + Magenta `#FF2D9A` primary.

Rules:
- Never use paywall badges, locked-quality patterns, or credit meters.
- Tokens live in one place when desktop lands (`apps/desktop/src/theme.rs`):
  `background / foreground / primary(magenta) / border / accent`.
- CLI/MCP stay unbranded (plain text / JSON). Branding applies to desktop UI only.
- Status bar / export button use primary magenta in both modes; body text uses
  foreground (near-black on white, near-white on black) for contrast.

Phase 1: headless only. This file reserves the tokens so Phase 4 theme work
matches light/dark properly.
