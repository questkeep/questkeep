---
bump: minor
type: breaking
---
Each placeholder in a script's arguments now stays one argument, even when its value has spaces or quotes, so placeholders need no quotes around them. Command Prompt scripts must be .bat or .cmd files, and values the Command Prompt would run as commands are refused; scripts can read them from the QK_ environment variables.
