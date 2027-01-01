---
version: alpha
name: RepoDock Quiet Workbench
description: Calm, borderless desktop workspace design system for RepoDock, built on tonal surface separation, generous breathing room, a strict 4-step typography scale, native macOS Overlay + Windows frameless chrome, and a quiet text-tab top navigation bar.
---

# RepoDock Quiet Workbench

## Overview

RepoDock Quiet Workbench prioritizes calm scanability and zero visual noise across hundreds of local and remote Git repositories. Rather than separating chrome with hairline borders, vertical rules, or boxed pill tracks, the window rests on a single continuous neutral canvas (`#F6F7F9` light, `#0F1013` dark) with an elevated workspace stage floating cleanly above it.

Key architectural principles:

- **Native macOS Overlay + Windows frameless chrome**: macOS runs with `decorations: true`, `titleBarStyle: "Overlay"`, `hiddenTitle: true`, and `trafficLightPosition: { x: 18, y: 22 }` so native traffic lights, rounded corners, drop shadow, and hover tiling work authentically inside the `48px` header. Windows/Linux run frameless (`set_decorations(false)`) with native shadow/corners and `44px` Fluent window buttons.
- **Quiet Editorial top navigation**: Primary workspaces (`仓库`, `工作区`, `用户与身份`, `系统设置`) sit directly as borderless `14px` text tabs beside the brand mark with a subtle `18px × 2px` cobalt active underline — eliminating heavy boxed segmented tracks and duplicate sidebar links.
- **Soft tonal surfaces over hard lines**: Cards, inputs, secondary buttons, and repository rows rely on soft tonal contrast and generous spacing rather than `1px` borders or `divide-y` hairlines.
- **Strict 4-step typography scale**: Every screen strictly uses `18px` (page/dialog title), `15px` (section/panel title), `14px` (all body UI, rows, buttons, inputs, nav), and `12px` (metadata, paths, badges, captions).

## Colors

```yaml
colors:
  light:
    primary: "#1A73E8"
    primaryHover: "#1557B0"
    accentCyan: "#06B6D4"
    accentSoft: "rgba(26, 115, 232, 0.09)"
    canvas: "#F6F7F9"
    surface: "#FFFFFF"
    surfaceRow: "#F2F4F7"
    surfaceRowHover: "#E9EDF2"
    surfaceInput: "#F2F4F7"
    surfaceSubtle: "#ECEEF2"
    surfaceDisabled: "#E5E7EB"
    textPrimary: "#17191C"
    textMuted: "#525866"
    textSubtle: "#687080"
    textDisabled: "#A0A7B4"
    border: "rgba(15, 23, 42, 0.06)"
    borderStrong: "rgba(15, 23, 42, 0.12)"
    success: "#137333"
    warning: "#B45309"
    danger: "#D93025"
  dark:
    primary: "#60A5FA"
    primaryHover: "#3B82F6"
    accentCyan: "#22D3EE"
    accentSoft: "rgba(96, 165, 250, 0.15)"
    canvas: "#0F1013"
    surface: "#16181D"
    surfaceRow: "#1D2027"
    surfaceRowHover: "#252932"
    surfaceInput: "#1D2027"
    surfaceSubtle: "#23262E"
    surfaceDisabled: "#2D313B"
    textPrimary: "#F5F7FA"
    textMuted: "#A6ADBB"
    textSubtle: "#8B93A3"
    textDisabled: "#5E6573"
    border: "rgba(255, 255, 255, 0.06)"
    borderStrong: "rgba(255, 255, 255, 0.12)"
    success: "#4ADE80"
    warning: "#FBBF24"
    danger: "#F87171"
```

## Typography

One primary sans family (`Plus Jakarta Sans` with system CJK fallbacks) plus `JetBrains Mono` strictly for paths, branch names, hashes, and tabular counters:

- **18px / 600 / -0.02em**: Primary view and dialog titles.
- **15px / 600 / -0.01em**: Section cards, preview pane titles, empty state headings.
- **14px / 400–600 / 1.5**: Top nav, sidebar entries, repository names, buttons, inputs, setting labels.
- **12px / 400–500 / 1.5**: Paths, descriptions, badges, timestamps, keyboard shortcuts, counts.

## Layout & Spacing

- **Titlebar**: `48px` on macOS (native `Overlay` traffic light safe zone of `72px` when not fullscreen), `44px` on Windows/Linux. Zero bottom border.
- **Sidebar Rail**: `244px` expanded (`64px` collapsed), hosting Smart Views, Smart Lists, Custom Lists, Tags, and quick bottom links to GitHub Accounts and Batch Tasks.
- **Elevated Workspace Stage**: Single rounded inset surface (`16px` radius) using diffused ambient shadow in light mode (borderless) and subtle `1px` contour in dark mode.
- **Footer Status Bar**: `32px` borderless bottom strip displaying global Git identity, account count, repo count, background sweep state, and shortcut hints.

## Elevation & Motion

- Single elevation declaration per surface (shadow or subtle dark-mode border, never heavy wireframe cages).
- Explicit CSS property transitions only (zero `transition: all`), hidden scrollbars globally, and full `prefers-reduced-motion` support.
- Focus rings use `2px solid var(--primary)` with `1px` offset across all interactive controls.
