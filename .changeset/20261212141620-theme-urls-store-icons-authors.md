---
bump: patch
type: breaking
plugins: [store, theme]
---
Themes load images and fonts only from their own plugin or from `data:` URLs. Store plugin icons are cleaned before they are shown.
