# A right press moves an open menu to the next target

Owner ask (2026-11-28): with a context menu open, right-clicking something else
should close the first menu and open the new one, as macOS and Telegram Desktop
menus do. Before this change the right press only closed the first menu, so it
took two right-clicks.

## Cause

Qiro's own menus (chat row, message, archive, folder tab, story, community,
playlist, link, top person, the reaction selector) sit on a `DismissLayer`. The
layer covers the window and occludes, so nothing behind it gets clicks, hover
or scroll (`dismiss_layer.rs`, PR #1396). That also kept the right press from
reaching the next row or message. The folder tab menu closed on a right press.
The other menus ignored it.

The kit's context menus (`ContextMenuExt`: shared media, members, sticker and
GIF panels, tabs) do not cover the window. A press outside closes them and the
same press opens the next one, so those already switched. Nothing in
`third_party/gpui-component` changes.

## Fix

`DismissLayer::menu` is a `DismissLayer` whose backdrop also handles a right
press. The press closes the menu and is then dispatched again once the frame is
drawn without the layer. GPUI hit tests against the last drawn frame, so the
redispatch draws first, as GPUI itself does before a key press. A redispatched
press that lands on another menu layer closes that one and stops there. A left
click outside still only closes the menu. Dialogs and panels keep
`DismissLayer::new` and ignore a right press.

## Tests

`src/ui/menu_switch_tests.rs` runs over the ready-chats demo: message to
message, chat row to chat row, and chat row to message and back, in Classic and
Floating, Standard and Compact, and solid and glass. It also covers the kit's
menus and Qiro's own menus handing over to each other. The tests fail without
the redispatch.
