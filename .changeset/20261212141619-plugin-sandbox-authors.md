---
bump: minor
type: breaking
plugins: [store]
---
Store plugins no longer get `permissions.folders` entries that are in, or contain, Questkeep's data folder; the plugin's details list the ones refused. Cover, background and news images must come from hosts the plugin declares, and Questkeep never starts anything in a folder the plugin may change.
