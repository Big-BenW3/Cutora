# Cutora Website — DESIGN.md

## Aesthetic direction
Dev-tool editorial: dark-first showcase hero, Germania One display type, magenta `#FF2D9A` as the single accent, generous whitespace, no gradients-on-white, no floating decoration.

## Tokens
- **Fonts:** Germania One (display: logo, h1, section titles, step numbers, tagline), Inter (body/UI), ui-monospace stack (code).
- **Light:** bg `#FFFFFF`, fg `#1A1A1A`, primary `#E6007A`, border `#E4E4E7`, card `#FFFFFF`, code `#F4F4F5`.
- **Dark:** bg `#0A0A0B`, fg `#F5F5F7`, primary `#FF2D9A`, border `#26262C`, card `#131317`, code `#16161B`.
- **Hero:** always dark (`#07070B` base) with a perspective grid floor receding to a magenta horizon — twinkling stars, glow band, travelling grid lines, film grain, pointer parallax, click rings. Light theme gets a blush-wash variant.
- **Radius:** 8–16px. Shadows tinted magenta, never pure black.
- **Motion:** `--ease-out: cubic-bezier(.23,1,.32,1)`; UI ≤300ms; scroll reveals 500ms (marketing tier); stagger 40/80ms; transform/opacity only (bars use scaleX, playhead uses translateX over cqw); hover motion gated behind `(hover:hover) and (pointer:fine)`; reduced-motion disables movement, SMIL paused via JS.

## Layout decisions
- Landing: sticky navbar (blur) → full-viewport hero (1-col, centered) → sticky scrollytelling How-it-works (max-visibility leader + dwell, per-step living mocks: drop-in chips, sweeping playhead, filling sliders, karaoke pulse, looping export) → 2-col feature grid → dev cards (typed terminal loop + agent-chat confirm sequence) + animated CLI→core←MCP diagram → centered FAQ → CTA card → 4-col footer.
- Features use 2-col grid (never 3-equal-cards-in-a-row).
- Docs: sticky sidebar (`height:100vh-57px`, inner scroll), themed scrollbars, tables scroll-x internally, live sidebar search (`/` to focus, Enter jumps).
- Touch targets ≥40px on icon buttons; focus-visible rings everywhere; visually-hidden h1 on landing.

## Known deviations (user-requested, intentional)
- Centered 1-col hero (god-mode prefers asymmetric above variance 4 — user explicitly wants centered dev-tool hero).
- Inter for body text (god-mode bans regular Inter as *primary* typeface; display face is Germania One per user request).
- Wordmark canvas removed per user request; tagline is the hero heading (no "Cutora" word in hero copy).

## Brand assets
- Logo mark: inline SVG `#cut-mark` (gradient `g1`), derived from `design/`.
- OS icons: hand-drawn geometric (Windows grid, Apple silhouette, Tux) in `index.html` symbols.
- Never: `cutcut` naming on site (binaries still `cutcut-*` — rename pending user decision), em dashes on landing, `Co-authored-by` trailers.

## Last updated
Phase 6 landing rebuild + animation review pass.
