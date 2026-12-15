# 3. Component States & Windows Keyboard Navigation

## Component State Matrix

| Component | Default | Hover | Active / Selected | Focus-Visible (Keyboard) | Disabled / Blocked |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Inventory Row** | Surface Card | Surface Elevated | Subtle accent tint | `2px solid` primary accent inset ring | `50%` opacity + `E: Off` badge |
| **Action Scope Card** | `1px` subtle border | `1px` strong border | `2px` primary (Unlink) or danger (Delete All) | `2px` outer ring + `2px` offset | Locked with inline blocker banner |
| **Primary Button** | Accent fill | Accent hover fill | Accent pressed fill | `2px` inner contrast + `2px` outer accent | Muted neutral fill + muted text |
| **Danger Button** | Danger tint + border | Solid danger fill | Darker danger fill | `2px` inner contrast + `2px` outer danger | Muted neutral fill + muted text |
| **Filter Pill** | Card surface + subtle border | Elevated surface | Accent tint + accent border | `2px solid` primary accent | N/A |

## Windows Interactions & Keyboard Navigation
- **Visible Focus:** Every interactive element renders a high-contrast `2px` focus ring on keyboard navigation (following Windows `FocusVisual` conventions).
- **Shortcuts:**
  - `Ctrl+K` / `Ctrl+F`: Focus global search bar.
  - `F5` / `Ctrl+R`: Trigger workspace rescan (`Esc` while scanning focuses `Stop scan`).
  - `Ctrl+B`: Toggle translucent left rail between full (`220px`) and compact (`56px`).
  - `↑` / `↓`: Move selection through Inventory rows or Recovery snapshots.
  - `Enter`: Open Skill Details from Inventory or inspect a Recovery snapshot.
  - `Delete`: Open **Change Preview** for the selected skill (defaults safely to *Remove from this agent* when filtered; never auto-deletes).
  - `Alt+Left` / `Esc`: Navigate back or cancel Change Preview.
  - `Shift+F10` / Right-Click: Native context menu (*Open in File Explorer*, *Copy Physical Path*, *Preview Removal*, *Reveal in Terminal*).
