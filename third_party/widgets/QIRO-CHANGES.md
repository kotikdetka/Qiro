# Changes made by the Qiro project

This directory is what `scripts/vendor-widgets.sh` copies from the upstream
commits in `VERSION`: widget-sandbox (no license file published at this tag,
see the decision doc), its pinned QuickJS fork (MIT, `quickjs/LICENSE`) and
twidget (BSD-3-Clause, `twidget/LICENSE`). The script then
applies `native/patches/twidget-qiro.patch`, which is every change to the
upstream files; changed code is marked `QIRO`. This file stays across a bump.
Background: `docs/decisions/message-widgets.md`.

## Changes

- `twidget/core/src/renderer.cpp`: a frozen widget gets no badge when the
  host's reason is empty. Qiro draws its own "Widget stopped" pill in the
  middle of the widget, as Telegram Desktop does, and the renderer's badge
  would sit under the message time in the bottom corner.

- `sandbox/packages/desktop/sandbox/include/twidget/widget_host.h`: the
  diagnostics lock is declared before the host thread. The validator and the
  renderer report diagnostics while they are built, and the host thread ran
  those reports before the lock existed, so a widget whose bundles were
  refused (CRLF bundles on Windows, #1425) aborted the app instead of
  stopping.

- `sandbox/packages/desktop/sandbox/src/intl.cpp`: BasicIntl gives the
  Windows `gmtime_s` no time before 1970. The CRT treats a negative time as
  an invalid parameter, and its default handler ends the app.

## Added by the script

- `twidget/generated/tw_ua_stylesheet.h`: the profile's UA layer from
  widget-sandbox's `packages/core/profile.json`, as twidget's CMakeLists.txt
  generates it at configure time.

Qiro's glue (`native/widget/qiro_widget.cpp`) and Rust backend
(`src/ui/widget_runtime/`) are Qiro's own code under its MIT license.
