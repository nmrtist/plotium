---
title: Preferences
description: Every setting in the Preferences window, by category.
---

Open Preferences with `Ctrl` + `,` (`Cmd` + `,` on macOS) or from the menus.
Preference changes are saved automatically and usually apply immediately; changes to
**Graphics processor** apply after a restart. **Reset to Defaults** restores
saved preferences except your recent-files list. AI connection preferences are described below.

## General

- **Remind me about results while following is paused** — show a brief
  notification when new AI results arrive while following is paused. You can
  resume following, dismiss the current reminder, or disable future reminders.
  Disabling this leaves result counts and error notifications available.
- **Object snapping** — snap plots and shapes to page and object guides, and
  snap whole pages and table sheets to nearby frame edges and the standard gap
  between frames. You can also toggle this from the **Arrange** tab. Hold `Alt` to
  bypass snapping for one drag. On macOS, a Force Touch trackpad also gives a
  light tap when a plot or shape snaps to a guide.
- **Equal scale for homonuclear 2D imports** — when both axes are frequency
  axes of the same nucleus, start an imported spectrum with equal F1/F2 scale
  if the wider range is no more than twice the narrower range. The imported
  plot keeps this initial setting even if you later change the preference.
  Change an individual plot with **Equal x/y scale (1:1)** under **Axes** in
  the Object inspector.
- **Keep source canvas when tiling its last object** — keep a page that a
  drag-to-tile move empties, instead of deleting it along with the drop. Off by
  default; hold `Alt` while releasing to reverse the choice for a single drop.
- **Project backup copies** — keep a chosen number of complete previous saves
  as hidden files beside each project. Each copy can be as large as the
  project; choose Off to disable.
- **Automatic updates** and **Update channel** — see
  [Updates](/reference/updates/). This section also shows the installed
  version, a **Check now** button, and **Restart now** once an update is
  ready. macOS `.app` installations use the DMG for the installed processor
  architecture and replace the complete application after exit.

## Appearance

- **Chrome theme** — light, dark, or follow the system appearance. This
  styles the application window; the look of your figures is set per canvas
  with canvas themes. On macOS and Windows, selections and highlights use the
  system accent color and update when you return to Plotium after changing it;
  Linux uses Plotium's default blue.
- **Canvas accent** — the color of selection outlines and handles, the layout
  grid, margin guides, and drag-to-tile previews. Pick a color, or use **Follow
  theme** to take it from the system accent color (macOS and Windows) or the
  chrome theme. Snap guides keep a contrasting
  color of their own so they stay distinct, and figure content and exported
  colors are never affected.
- **Reduce motion** — replaces interface animations, such as sidebars sliding
  open and closed, sliding tab highlights, dialog fades, and zoom-to-fit
  glides, with immediate changes.
  **Follow system** uses the macOS or Windows accessibility setting. On Linux,
  where no system setting can be read, the default keeps animations on.
- **UI scale** — the size of all interface text and controls, per display.
  Automatic picks a physically legible size from the display's reported pixel
  density; the manual choices and the `Ctrl` + `+` / `Ctrl` + `-` shortcuts
  override it for the current display only.
- **Graphics processor** — decides whether Plotium prioritizes lower power use or
  graphics performance when it starts. **Power saving** is the default and
  suits most users. Try **High performance** if you see display problems.
  Changes take effect after a restart.

## Processing

- **Default ILT regularization (λ)** — the λ offered when you build an ILT DOSY
  map for a dataset with no earlier ILT result to take it from. Accepts
  `0.000001` to `1000`; the default is `0.01`. A λ typed into the **DOSY**
  card applies to that dataset and leaves this default unchanged. See
  [DOSY diffusion analysis](/guides/dosy/).

## Export

- **Embed view snapshots** — save each plot's on-screen view into the
  `.plotium` file.
- **Raster resolution** — the default pixel density (72–1200 dpi) for bitmap
  exports. A DPI typed into one export dialog applies to that export alone and
  leaves this default unchanged; searching `export DPI` in the
  [command palette](/reference/command-palette/) opens this page.

## Recent

The files, folders, and projects you opened recently — the same list as
**File → Open Recent** and the welcome screen — with a **Clear recent files**
button.

## AI connections (MCP)

Connect an external AI client to inspect your project and make supported edits.
Click the robot in the Ribbon to open this page directly.

| Control | What it does |
| --- | --- |
| **Enable MCP** | Allows local AI clients to connect. Enabled if you allow access during first launch. Your choice persists across restarts |
| **Access → Read and modify** | Allows supported edits, with normal Undo and Redo. This is the default permission |
| **Access → Read only** | Allows inspection and previews; blocks further edits, including prepared changes |
| Codex / Claude Code → **Add** | Adds Plotium to the installed client's MCP configuration |
| **Add to Claude Desktop…** | Opens the extension installer on macOS and Windows; confirm installation in Claude Desktop |
| **Manual configuration and diagnostics** | Provides configuration for other clients and connection details for troubleshooting |

The settings are remembered across restarts. See
[Connect an AI client](/ai/connect/) for setup, and
[Access, review and undo](/ai/control-and-review/) for what each access level
allows, the robot icon and troubleshooting.
