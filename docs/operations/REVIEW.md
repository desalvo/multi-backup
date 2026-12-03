# r256 documentation review

The core-only dependency migration replaces chrono with time 0.3.55.
No user-facing command, archive layout, retention policy, date syntax, identity,
plugin version or compatibility claim changes. Wire formats are explicitly
regression-tested: archive/journal RFC3339 AutoSi +00:00 and six-digit Z,
compact microsecond names, AWS date/stamp, and Object Lock expiry comparisons
in UTC. The previous qualification of source and destination providers is unchanged.
The architecture manual's release security gate remains blocked pending server OIDC
chrono/RSA and desktop GUI dependencies. Do not mark the RC qualified.

## r258 server audit timestamp
Direct server chrono use is removed by reusing the r256 core UTC formatter. The audit timestamp wire representation is unchanged; no CLI, UI, auth flow, retention policy or provider readiness changes. OIDC's transitive chrono/RSA remain explicitly unresolved. No advisory is waived. The CI checks locked resolution, audit/auth/security tests and the remaining dependency tree.
