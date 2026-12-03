# r256 documentation review

The core-only dependency migration replaces chrono with time 0.3.55.
No user-facing command, archive layout, retention policy, date syntax, identity,
plugin version or compatibility claim changes. Wire formats are explicitly
regression-tested: archive/journal RFC3339 AutoSi +00:00 and six-digit Z,
compact microsecond names, AWS date/stamp, and Object Lock expiry comparisons
in UTC. The previous qualification of source and destination providers is unchanged.
The architecture manual's release security gate remains blocked pending server OIDC
chrono/RSA and desktop GUI dependencies. Do not mark the RC qualified.
