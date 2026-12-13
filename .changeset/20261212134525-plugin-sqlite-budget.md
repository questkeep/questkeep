---
bump: patch
type: security
plugins: [store]
---
Store plugins' database queries stop when the plugin call runs out of time, and answers larger than 16 MB are refused with an error.
