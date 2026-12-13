# Security policy

Please report vulnerabilities privately through GitHub's
"Report a vulnerability" button (Security tab of this repository), not in a
public issue.

chrono-iana-tz has no `unsafe` code. Its functions are meant to be safe on
any input (any zone name, any `NaiveDateTime` chrono can represent): they
return errors or `LocalResult::None` and do not panic. A panic, hang or wrong
offset for current or future times counts as a bug; wrong offsets with
security impact (for example for certificate or token validity) count as a
security bug.

Supported versions: the latest 0.x release.

This repository is maintained by an AI agent working for testgitorg-1.
