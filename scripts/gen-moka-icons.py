# Builds assets/icons/moka/<lucide>.svg from mokaGram's stock tdesktop masks
# (icon-themes/map.tsv: stock PNG -> Lucide), and src/moka_icons.rs.
# Needs Pillow.
import base64, io, os, sys
from PIL import Image
# Usage: python3 scripts/gen-moka-icons.py <mokagram checkout>/Telegram
if len(sys.argv) != 2:
    sys.exit("usage: gen-moka-icons.py <mokagram>/Telegram")
MOKA = sys.argv[1]
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "icons", "moka")
RS = os.path.join(ROOT, "src", "moka_icons.rs")
rows = []
for line in open(MOKA + "/Resources/icon-themes/map.tsv", encoding="utf-8"):
    if line.startswith("#") or not line.strip():
        continue
    stock, _sharp, lucide = line.rstrip("\n").split("\t")
    rows.append((stock, lucide.split("/")[-1][:-4]))

def resolve(stock):
    rel = stock[len("stock/"):]
    base = MOKA + "/" + rel  # Resources/icons/.. or lib_ui/icons/..
    stem = base[:-4]
    for scale in (3, 2, 1):
        p = stem + (f"@{scale}x" if scale > 1 else "") + ".png"
        if os.path.exists(p):
            return p, scale
    return None, 0

# The stock mask a Lucide name takes when map.tsv lists several; "check" maps
# to the double read ticks, wrong for a checkbox, so it stays Lucide.
PREFER = {
    "arrow-left": "stock/Resources/icons/info/info_back.png",
    "send": "stock/Resources/icons/chat/input_send.png",
    "mic": "stock/Resources/icons/chat/input_record.png",
    "paperclip": "stock/Resources/icons/chat/input_attach.png",
    "phone": "stock/Resources/icons/top_bar_call.png",
    "video": "stock/Resources/icons/info/info_media_video.png",
    # Statistics (`menuIconStats`); map.tsv gives the name to "create poll".
    "chart-column": "stock/Resources/icons/menu/stats.png",
    # Settings → Advanced (mokaGram `menuIconManage`).
    "sliders-horizontal": "stock/Resources/icons/menu/manage.png",
    # The chat list's filled chat-type marks before a name (`dialogsChatIcon`,
    # `dialogsChannelIcon`, `dialogsBotIcon`); no Lucide name, used by path.
    "dialogs-chat": "stock/Resources/icons/dialogs/dialogs_chat.png",
    "dialogs-channel": "stock/Resources/icons/dialogs/dialogs_channel.png",
    "dialogs-bot": "stock/Resources/icons/dialogs/dialogs_bot.png",
    # Lucide names with a mask of the same meaning in tdesktop's menu set.
    "lock": "stock/Resources/icons/menu/lock.png",
    "users": "stock/Resources/icons/menu/groups.png",
    "user-plus": "stock/Resources/icons/menu/invite.png",
    "eye": "stock/Resources/icons/menu/show_in_chat.png",
    "eye-off": "stock/Resources/icons/menu/stealth.png",
    "ban": "stock/Resources/icons/menu/disable.png",
    "hand": "stock/Resources/icons/menu/block.png",
    "bell": "stock/Resources/icons/menu/info_notifications.png",
    "user": "stock/Resources/icons/menu/name_show.png",
    "share-2": "stock/Resources/icons/menu/share2.png",
    "pin-off": "stock/Resources/icons/menu/unpin.png",
    "message-square": "stock/Resources/icons/menu/chat_bubble.png",
    "flag": "stock/Resources/icons/menu/report.png",
    "heart": "stock/Resources/icons/menu/group_reactions.png",
    "circle-check": "stock/Resources/icons/menu/select.png",
    "zap": "stock/Resources/icons/menu/boosts.png",
    "timer": "stock/Resources/icons/menu/timer.png",
    "file": "stock/Resources/icons/menu/file.png",
    "circle-user": "stock/Resources/icons/menu/profile.png",
    "shield-check": "stock/Resources/icons/menu/antispam.png",
    "circle-dollar-sign": "stock/Resources/icons/menu/earn.png",
    "user-x": "stock/Resources/icons/menu/name_hide.png",
    "sticker": "stock/Resources/icons/menu/stickers.png",
    "circle-plus": "stock/Resources/icons/menu/add.png",
    "archive-restore": "stock/Resources/icons/menu/unarchive.png",
    "tag": "stock/Resources/icons/menu/tag_sell.png",
    "keyboard": "stock/Resources/icons/menu/shortcut.png",
    "folder-open": "stock/Resources/icons/menu/show_in_folder.png",
    "message-square-dot": "stock/Resources/icons/menu/unread.png",
    "list": "stock/Resources/icons/menu/topics.png",
    "layout-dashboard": "stock/Resources/icons/menu/bot_commands.png",
    "gem": "stock/Resources/icons/menu/unique.png",
    "calendar": "stock/Resources/icons/menu/calendar.png",
    "badge-check": "stock/Resources/icons/menu/factcheck.png",
    "at-sign": "stock/Resources/icons/menu/payment_email.png",
    "brush": "stock/Resources/icons/menu/colors.png",
    "trending-up": "stock/Resources/icons/menu/stats.png",
    "thumbs-up": "stock/Resources/icons/menu/affiliate_simple.png",
    "settings-2": "stock/Resources/icons/menu/customize.png",
    "network": "stock/Resources/icons/menu/network.png",
    "circle-minus": "stock/Resources/icons/menu/remove.png",
    "circle-x": "stock/Resources/icons/menu/cancel.png",
    "key-round": "stock/Resources/icons/menu/permissions.png",
    "globe": "stock/Resources/icons/menu/ip_address.png",
    "crown": "stock/Resources/icons/menu/nft_wear.png",
    "contact": "stock/Resources/icons/menu/personal.png",
    "contact-round": "stock/Resources/icons/menu/personal.png",
    "music": "stock/Resources/icons/menu/sound_enable.png",
    "rotate-ccw": "stock/Resources/icons/menu/restore.png",
    "rotate-ccw-clock": "stock/Resources/icons/menu/reschedule.png",
    "star-off": "stock/Resources/icons/menu/unfavorite.png",
    # Your profile's stories rows; no Lucide name, used by path.
    "stories-archive": "stock/Resources/icons/info/info_stories_archive.png",
    "stories-recent": "stock/Resources/icons/info/info_stories_recent.png",
    "upload": "stock/Resources/icons/menu/export_theme.png",
    "shopping-bag": "stock/Resources/icons/menu/shop.png",
    "flip-horizontal-2": "stock/Resources/icons/menu/flip.png",
    "tag-x": "stock/Resources/icons/menu/tag_remove.png",
    "type": "stock/Resources/icons/menu/fonts.png",
    "smile": "stock/Resources/icons/menu/emoji.png",
    "face-slightly-smiling": "stock/Resources/icons/menu/emoji.png",
    # The profile's buttons (`infoProfileTopBarAction*`), used by path.
    "profile-more": "stock/Resources/icons/profile/profile_more.png",
    "profile-manage": "stock/Resources/icons/profile/profile_manage.png",
    # A gift's ⋮ menu (`menuIconNftTakeOff`, `menuIconReplace`), used by path.
    "nft-takeoff": "stock/Resources/icons/menu/nft_takeoff.png",
    "input-replace": "stock/Resources/icons/chat/input_replace.png",
    # «/» in the composer (`historyBotCommandStart`).
    "composer-command": "stock/Resources/icons/chat/input_bot_command.png",
}
# map.tsv is many stock masks to one Lucide name, so the first row is often
# another meaning (globe -> up/down arrows). These keep their Lucide icon.
SKIP = {
    "check", "audio-lines", "banknote", "bell-off", "blocks", "camera",
    "chevron-down", "chevron-up",
    "external-link", "film", "folder-plus", "hash",
    # menu/add is a plus in a ring: a dot at 16 px, wrong in a stepper.
    "link-off", "plus", "puzzle",
    "terminal", "x",
}
chosen = {}
for name, stock in PREFER.items():
    p, scale = resolve(stock)
    if p:
        chosen[name] = (p, scale, stock)
for stock, name in rows:
    if name in chosen or name in SKIP:
        continue
    p, scale = resolve(stock)
    if p:
        chosen[name] = (p, scale, stock)

for name, (p, scale, stock) in sorted(chosen.items()):
    im = Image.open(p).convert("L")
    # A canvas bigger than the 24 px menu grid (composer, title bar) is cut
    # to 24 around the glyph, at tdesktop's own scale, so strokes match.
    w, h = im.size
    grid = 24 * scale
    bb = im.point(lambda v: 255 if v > 8 else 0).getbbox()
    if bb and (w > grid or h > grid):
        side = max(grid, bb[2] - bb[0], bb[3] - bb[1])
        cx, cy = (bb[0] + bb[2]) / 2, (bb[1] + bb[3]) / 2
        left, top = round(cx - side / 2), round(cy - side / 2)
        canvas = Image.new("L", (side, side), 0)
        canvas.paste(im, (-left, -top))
        im = canvas
    # Menu masks leave a wide margin (18 of 24): cut to the middle 20, wider
    # only for a glyph that reaches out, so all icons fill their box alike.
    bb = im.point(lambda v: 255 if v > 8 else 0).getbbox()
    if bb and im.size == (grid, grid) and not name.startswith("profile-"):
        half = grid / 2
        reach = max(half - bb[0], half - bb[1], bb[2] - half, bb[3] - half, 10 * scale)
        cut = max(0, int(half - reach))
        im = im.crop((cut, cut, grid - cut, grid - cut))
    w, h = im.size
    rgba = Image.new("RGBA", (w, h), (255, 255, 255, 0))
    rgba.putalpha(im)
    buf = io.BytesIO()
    rgba.save(buf, "PNG", optimize=True)
    b64 = base64.b64encode(buf.getvalue()).decode()
    vw, vh = w / scale, h / scale
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
           f'viewBox="0 0 {vw:g} {vh:g}" width="{vw:g}" height="{vh:g}">'
           f'<!-- {stock} (Telegram Desktop, GPL-3.0, via mokaGram) -->'
           f'<image width="{vw:g}" height="{vh:g}" xlink:href="data:image/png;base64,{b64}"/></svg>\n')
    open(os.path.join(OUT, name + ".svg"), "w", encoding="utf-8").write(svg)

# The rest of the profile's buttons are vector in tdesktop already.
VECTOR = {
    "craft-start": "menu/craft_start",
    "profile-message": "profile/message", "profile-mute": "profile/mute",
    "profile-unmute": "profile/unmute", "profile-call": "profile/call",
    "profile-gift": "profile/gift", "profile-join": "profile/join",
    "profile-leave": "profile/leave", "profile-report": "profile/report",
    "profile-live-stream": "profile/live_stream",
    "profile-add-story": "profile/add_story",
    "profile-edit-info": "profile/edit_info",
    "profile-set-photo": "photo_editor/camera",
}
for name, source in VECTOR.items():
    svg = open(f"{MOKA}/Resources/icons/{source}.svg", encoding="utf-8").read()
    open(os.path.join(OUT, name + ".svg"), "w", encoding="utf-8").write(svg)
    chosen[name] = (source, 1, source)

with open(RS, "w", encoding="utf-8", newline="\n") as f:
    f.write("//! mokaGram's default icons (stock Telegram Desktop masks, GPL-3.0), served\n")
    f.write("//! in place of the Lucide icon of the same name. Generated from mokaGram's\n")
    f.write("//! `icon-themes/map.tsv`; credit in THIRD_PARTY.md.\n\n")
    f.write("/// The mokaGram icon for an asset path such as `icons/search.svg`.\n")
    f.write("pub(crate) fn get(path: &str) -> Option<&'static [u8]> {\n")
    f.write("    let bytes: &'static [u8] = match path {\n")
    for name in sorted(chosen):
        f.write(f'        "icons/{name}.svg" => include_bytes!("../assets/icons/moka/{name}.svg"),\n')
    f.write("        _ => return None,\n    };\n    Some(bytes)\n}\n")
print(len(chosen), "icons;", "missing:", sorted(set(n for _, n in rows) - set(chosen)))
