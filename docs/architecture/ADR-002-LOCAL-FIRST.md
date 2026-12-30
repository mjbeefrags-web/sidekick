# ADR 2: Local first

**Status:** accepted, 2026-12-29

**Decision.** Everything Sidekick keeps is on the PC. There is no account and no server of ours. Models on the PC, through Ollama, are a complete way to use it. The cloud is a choice, labelled every time.

**Consequences**

- Destination is part of the data, not decoration: each reply records where it was made.
- Agreeing to a remote Ollama model covers one model at one address.
- Moving a conversation to a new recipient asks first, because it would carry the earlier messages along.
- No sync between PCs and no recovery if the disk is lost.
- The database isn't encrypted by Sidekick. Anyone signed in to the Windows account can read it, as with other files there. Device encryption covers a lost PC.
