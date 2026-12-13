---
bump: minor
type: security
---
Installing a plugin over one with the same id from another source (the plugin registry, or a file or folder) now warns, backs up the plugin's data and asks you to approve the folders it may change again. Installs from a file or folder back up the plugin's data before replacing it, like registry updates do.
