---
bump: minor
type: breaking
plugins: [store]
---
Store plugins declare the kinds of links they open in `permissions.launcher.uriSchemes`; Questkeep opens only those and https links for them. Plain `http://` permissions are now only for this PC and the local network (with an optional port).
