---
name: Bug report
about: Report a bug, crash, or unexpected behavior in ADB Mirror
title: "[Bug] "
labels: bug
assignees: ""
---

## Describe the Bug
A clear and concise description of what went wrong.

## Steps to Reproduce
1. Launch ADB Mirror / run `adb-mirror ...`
2. Click / perform ...
3. Observe error:

## Expected Behavior
What you expected to happen.

## Environment
- **Windows version:** (e.g. Windows 11 24H2 x64)
- **ADB Mirror version:** (run `adb-mirror --version`)
- **Connected Android device(s):** (model, OEM/ROM e.g. Pixel / Xiaomi HyperOS / OPPO ColorOS / Huawei EMUI, Android version, USB or Wi-Fi)

## Diagnostics (`adb-mirror doctor --json`)
```json
Paste output of `adb-mirror doctor --json` here (redact private IPs if needed)
```

## Logs (Optional)
If mirroring failed, paste the last ~20 lines of `%LOCALAPPDATA%\adb-mirror\logs\<serial>.log`.
