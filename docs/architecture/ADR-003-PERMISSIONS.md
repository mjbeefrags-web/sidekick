# ADR 3: Permissions are enforced outside the model

**Status:** accepted, 2026-12-29

**Context.** Text in a file or on a page can tell a model what to do, and no prompt reliably prevents that. So a model has to be treated as someone who may have been persuaded.

**Decision**

1. The set of tools is fixed when the app is compiled. There is no shell, script or general file tool.
2. Each tool has a risk level. Level 1 reads. Level 2 acts in a way that can be undone, and always asks. Level 3 is anything sensitive or permanent, and doesn't exist here.
3. Ask mode doesn't offer or run level 2 at all.
4. An approval is built by the core from checked arguments, bound to them by a fingerprint, used once, and expires after five minutes. The page returns only an id, the fingerprint and yes or no.
5. Everything is checked again right before it runs.
6. The card names outside text the model had read, shows characters that would otherwise be invisible, requires long text to be read to the end, and ignores answers in its first moment on screen.

**Turned down.** "Always allow" for actions: convenient, and exactly what an attacker needs. Letting a second model judge requests: it can be persuaded too.

**Price.** More questions than some people would like. Read tools can be set to Allow to reduce them.
