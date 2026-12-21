# Motion

Lapis Launcher feels alive but stays under the user's control. Motion is built from CSS keyframes, Svelte transitions and one small tween helper — no animation library.

## Settings

`Settings → Appearance → Animations` has three options:

| Mode | Effect |
| --- | --- |
| **Full** | Every animation runs at its designed duration (default). |
| **Reduced** | Durations are shortened (about 35%) and large-distance movement is reduced; content still fades in. |
| **Off** | All durations become 0. Nothing slides, fades or counts; state changes instantly. |

The mode is stored as `data-motion` on `<html>`. The OS `prefers-reduced-motion: reduce` setting always wins: if the user picked Full but the OS asks for reduced motion, the launcher behaves as Reduced. If the OS setting changes, the effective motion updates without a restart.

Every animated Svelte call uses `app.dur(ms)` for its duration, so the three modes apply everywhere at once. CSS animations are gated by `[data-motion='off']` and `[data-motion='reduced']` rules in `app.css`.

## What moves

| Moment | Motion |
| --- | --- |
| **Splash** | Gem floats and shimmers; a loading bar sweeps under the title. The splash overlay fades out after boot. It is skipped when "Show the splash animation on start" is off. |
| **Page changes** | New screens fly up 10 px and fade in with a cubic-out curve (320 ms); the old screen fades out (110 ms). |
| **Lists and cards** | Staggered entrance: cards fade and rise in sequence as a screen opens. Stagger delays are small (about 30–40 ms per item) and capped. |
| **Cards on hover** | Small lift and border glow. |
| **Play button** | Idle: subtle gradient sheen. Hover: lift and glow. Press: quick scale down. Busy: indeterminate bar / ring with "Preparing…" text, label changes to progress phase. Running: green "Running" state. Error: shake and red state. |
| **Progress** | Progress bars tween their width; progress rings tween their arc; byte counts and percentages tween with `Tween`. |
| **Toasts** | Slide in from the corner, fade out; auto-dismiss. |
| **Modals and drawers** | Backdrop fades; panel scales or slides in (drawers slide from the right, Project drawer from the right, Modals scale from 0.96). Escape closes them. |
| **Tabs** | Active tab underline slides; tab panel content fades in. |
| **Theme switch** | Colours change through CSS variables; the active preview gets a ring. |
| **Offline warnings** | The warning card in the offline dialog slides in when the dialog opens. |
| **Task center** | Drawer slides in from the right. |

## Accessibility

- `prefers-reduced-motion` is respected without any user action (CSS media query plus `matchMedia` in the app store).
- With animations Off, `app.dur()` returns 0 for Svelte transitions, so elements appear and disappear without animation.
- Focus is never moved by animation. Modals and drawers trap focus and restore it on close.
- Keyboard: Tab order follows visual order; Escape closes dialogs, drawers and the task panel; Enter/Space activate buttons; the skip-to-content pattern is not needed because the sidebar is short and navigable with landmarks (`nav`, `main`).
- ARIA: dialogs use `role="dialog"` and `aria-modal="true"`; tabs use `role="tablist"`, `role="tab"`, `aria-selected`; progress bars use `role="progressbar"` with values; toasts use `aria-live="polite"`; the splash uses `role="status"`.
- Animation never conveys the only copy of information: every animated state also has text and colour.
