# AMBO visual identity — Amber & Gold (proposal)

AMBO should feel like a small, carefully crafted desktop organizer rather
than an infrastructure dashboard. Its identity is independent from other
Ayo projects.

## Palette

| Token | Hex | Role |
|---|---|---|
| Canvas | #100D0B | Warm near-black |
| Rail | #17120F | Navigation |
| Panel | #211A15 | Raised surfaces |
| Line | #493626 | Subtle borders |
| Gold | #E3BC67 | Brand, headings, folder destinations |
| Orange | #F39C34 | Active states and actions |
| Ink | #F2E7D2 | Main text |
| Muted | #C8BDAA | Secondary text |

Use metallic gradients sparingly (logo and introductory panel).
No continuous animation, blue or turquoise accents, or large neon glows.
Buttons have 9 px corners, 220 ms hover transitions and a 120 ms press movement. Panels have
15–16 px corners. Use the system font for now, with distinct type sizes.
Use native Slint client-side window decorations with compositor-managed moving and resizing.

## Navigation

Overview, Rules, Paths, History, Settings and About. Paths has its own
page. Avoid charts that don't communicate useful data.

## First design preview

The navigation and sample rule preview are interactive. All data are
explicitly illustrative; no files are accessed or moved and no service
is controlled. The default 30 second interval is a design value only.

Review the prototype on Fedora at normal and high DPI. Keyboard navigation
and accessibility of the custom controls still need implementation and testing.
The palette, proportions and typography can be revised after visual review.

## Motion pass

- 360 ms sliding orange navigation marker.
- 420 ms horizontal transition between persistent pages in a clipped viewport.
- 1450 ms Amber Trail sample rule bar, only when requested by the user.
- No animations or periodic timers while idle. The sample bar is not a real
  progress indicator and does not run the sorting engine.
- Fedora visual testing and reduced-motion / keyboard support remain open.

## Amber Orbit hover effect

Prototype for action buttons: two luminous heads start at top and bottom
centres, moving clockwise along the rounded border with tapered gold-orange
trails. One full revolution takes 1800 ms; it repeats only while hovered.
Leaving the control hides the effect and resets its position. The reusable
Slint component uses 60 trail particles and two heads, with no external assets.
Initial rollout is limited to View rules and Preview match / Reset preview.
Visual tuning, compilation on Fedora and idle/hover GPU measurements remain open.

### Button contrast refinement

Use dark brown interiors (#291E16 / #302116), gold labels (#E3BC67),
and a 2 px orange outline (#89582D idle, #A9692E primary idle,
#D87B28 hovered). Keep the interior dark while hovered. The particle
path follows the outline centre (1 px inset, 8 px corner radius).
The tails use 30 densely spaced particles per head with quadratic opacity
falloff to reduce visible gaps. This replaces the solid orange action fill.
The 1800 ms orbit timing is unchanged. Visual verification is pending.

## Full UI preview

Six-page mockup with the agreed visual scope. Navigation, local text inputs,
switches and selections, plus the illustrative rule test and service toggle,
are UI-only. Statistics, folder paths, operations and status are examples.
No daemon, filesystem access, persistence, real rule evaluation,
folder picker, notifications, undo or external-link launch is wired.
The accepted Amber Orbit component is unchanged. Review on Fedora before
attaching any real functions. Animated statistic values remain to be added.

## UI language selection

The full preview uses a separate reactive Slint catalog in i18n.slint.
Polish is the initial locale, with English and Ukrainian selectable in Settings.
The interface updates immediately without restart, including notices and sample
statistics. Locale choice is not persisted yet; example paths stay literal and
are never accessed. Other controls remain UI-only. Test translations and layout
on Fedora, especially at minimum window size.

## Amber Trail

The rule-test preview now uses a reusable linear Amber Trail component.
A warm-white head travels left to right in 1450 ms, drawing a gold-to-orange
line with a 112 px luminous wake. The wake and head fade over 240 ms on
completion, leaving the completed line. The translated example result is
shown when the animation ends. Reset clears the preview. No repeated timer,
real rule evaluation or filesystem access is introduced. Amber Orbit is unchanged.

## Amber Signature

A transparent vector signature occupies the free sidebar area below About,
above the existing slogan. Its original letter outlines and underline are
stored in assets/amber-signature.svg. The native Slint overlay follows the
same two cubic Bezier curves. Rust schedules a cosmetic pulse using one-shot
GUI timers with a randomized 4–12 second idle interval. Each passage takes
about 1.85 seconds, followed by the remaining tail (2.1 seconds total).
No new dependency, continuous frame timer, or service logic is introduced.
The signature is static between pulses; all existing controls are retained.
Visual and build verification on Fedora are pending.

### Signature visibility correction

The original HTML preview's cubic underline geometry is retained exactly.
Its stroke is increased from 8 to 20 artwork units for a readable ~1.6 px
line at sidebar scale; solid gold keeps the underline visible. Rust now
updates an explicit phase property every 16 ms only during an impulse.
The first pulse starts after 900 ms, subsequent pulses after 4–12 s idle.
The frame timer is stopped in idle intervals. The Slint overlay is kept
instantiated and shown during each pulse, with a brighter head and denser tail.
Fedora runtime verification remains necessary.

### Approved Rouge Script signature

The approved standalone SVG replaces the previous artwork byte for byte.
Rouge Script glyphs are outlines, with a custom variable-width flourish and
gold gradient. The Slint overlay uses the exact two cubic centerline segments
in the SVG's 360 × 190 viewBox, preserving its aspect ratio at 176 px wide.
Existing Rust random pulse scheduling is unchanged. No JavaScript or font
runtime dependency. Visual/build verification on Fedora remains open.

### Custom title bar and signature sizing

The approved SVG artwork and its exact curve are unchanged. Display width
increases from 176 to 188 logical pixels (+6.8%), using 6 px of sidebar
padding on either side while keeping the navigation rail at 220 px.
The window now uses Slint's own 38 px dark title bar, a restrained gold
separator, native WindowMoveArea, a 5 px resize border, minimize,
maximize/restore (including double click) and close controls. No extra
Rust or UI dependencies, icon redesign or service behavior changes.
The default and minimum window heights increase by 38 px to preserve
content space. Validate drag, resize, maximize and restore on Fedora/KDE,
including Wayland and X11 where available.

### Amber Seal — sidebar icon

The approved bold-chevron A SVG is stored byte-for-byte as
assets/amber-seal.svg. The upper-left 46 px logo uses the transparent
SVG directly rather than placing it on the previous rounded gold square.
Other locations and the Amber Signature are unchanged. The brush perimeter
was extracted from the user-supplied Freepik archive; its redistribution
license has not yet been established. Treat it as prototype artwork and
resolve licensing before release. Fedora visual/build verification pending.
