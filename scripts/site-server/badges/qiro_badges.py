"""The Telegram bot that sells Qiro badges, and the list of them the app reads.

    python qiro_badges.py <state folder>

The folder holds `badges.db` (private) and `badges.json`, which nginx serves
as https://qirogram.com/api/v1/badges (read by `src/qiro_badge.rs`):

    {"badges": [{"userId", "level", "shape", "emojiId", "caption"}]}

BOT_TOKEN and CRYPTO_TOKEN (@CryptoBot, may be empty: then only Stars are
taken) come from the environment and are never logged.
"""

import asyncio
import html
import json
import logging
import os
import sqlite3
import sys
import unicodedata
from contextlib import suppress
from pathlib import Path

OWNER = 8987075202
MAX_CAPTION = 64
STARS = {0: 0, 1: 249, 2: 374, 3: 498}
RUBLES = {0: 0, 1: 300, 2: 450, 3: 600}
LEVELS = {
    1: ("Значок", "серая печать у имени и строка «Поддерживает Qiro»"),
    2: ("Свой вид", "цветной значок, восемь форм на выбор"),
    3: ("Полностью свой", "любой премиум-эмодзи вместо значка и своя подпись"),
}
# Also in the client (`src/qiro_badge.rs`), in the order of shapes.png.
SHAPES = {
    "mark": "Знак", "circle": "Круг", "tile": "Иконка", "seal": "Печать",
    "shield": "Щит", "bubble": "Сообщение", "comb": "Сота", "spark": "Искра",
}
# Custom emoji of Telegram's public packs, and the plain one shown without them.
EMOJI = {
    "seal": ("5938252440926163756", "✅"), "brush": ("6050847684355428245", "🎨"),
    "gem": ("6037083366438737901", "💎"), "star": ("6028338546736107668", "⭐"),
    "coin": ("5904462880941545555", "🪙"), "smile": ("6028315147754278596", "🙂"),
    "back": ("5960671702059848143", "⬅️"), "yes": ("5774022692642492953", "✅"),
    "no": ("5774077015388852135", "❌"),
    # Coloured, for texts; those above take the colour of the button's text.
    "Shield": ("5251203410396458957", "🛡"), "Palette": ("5431456208487716895", "🎨"),
    "Gem": ("5427168083074628963", "💎"), "Crown": ("5217822164362739968", "👑"),
    "Star": ("5438496463044752972", "⭐"), "Party": ("5461151367559141950", "🎉"),
    "Clock": ("5413704112220949842", "⏰"), "Warning": ("5447644880824181073", "⚠️"),
    "Yes": ("5427009714745517609", "✅"), "No": ("5210952531676504517", "❌"),
    "Write": ("5470060791883374114", "✍️"),
}
LEVEL_EMOJI = {1: ("seal", "Shield"), 2: ("brush", "Palette"), 3: ("gem", "Gem")}
INVOICE_LIVES = 3600
CHECK_EVERY = 10
log = logging.getLogger("qiro-badges")


class Store:
    """Who paid for what and how their badge looks.

    A payment buys the way `was` -> `level`, so the level is what the paid
    ways reach from 0: a refund takes back exactly its own step.
    """

    def __init__(self, folder: Path):
        self.public = folder / "badges.json"
        self.db = sqlite3.connect(folder / "badges.db", isolation_level=None)
        self.db.row_factory = sqlite3.Row
        self.db.executescript("""
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS payments (
                id TEXT PRIMARY KEY, user_id INTEGER NOT NULL,
                was INTEGER NOT NULL, level INTEGER NOT NULL,
                state TEXT NOT NULL
                    CHECK (state IN ('open', 'paid', 'closed', 'refunded')));
            CREATE TABLE IF NOT EXISTS looks (
                user_id INTEGER PRIMARY KEY, shape TEXT NOT NULL DEFAULT 'seal',
                emoji_id TEXT, caption TEXT, removed INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS reviews (
                id INTEGER PRIMARY KEY AUTOINCREMENT, user_id INTEGER NOT NULL,
                emoji_id TEXT, caption TEXT,
                state TEXT NOT NULL DEFAULT 'waiting' CHECK (state IN
                    ('waiting', 'approved', 'rejected', 'replaced')));
        """)
        self.publish()

    def level(self, user: int) -> int:
        ways = self.db.execute(
            "SELECT was, level FROM payments WHERE user_id = ? AND state = 'paid'"
            " ORDER BY was, level", (user,)).fetchall()
        reached = {0}
        for way in ways:
            if way["was"] in reached:
                reached.add(way["level"])
        return max(reached)

    def look(self, user: int) -> sqlite3.Row:
        self.db.execute("INSERT OR IGNORE INTO looks (user_id) VALUES (?)", (user,))
        return self.db.execute(
            "SELECT * FROM looks WHERE user_id = ?", (user,)).fetchone()

    def open_invoice(self, id: str, user: int, was: int, level: int):
        self.db.execute("INSERT INTO payments VALUES (?, ?, ?, ?, 'open')",
                        (id, user, was, level))

    def open_invoices(self) -> list[str]:
        return [row["id"] for row in self.db.execute(
            "SELECT id FROM payments WHERE state = 'open'")]

    def paid(self, id: str, user: int, was: int, level: int) -> bool | None:
        """None: counted before. False: paid, but it raised nothing."""
        before = self.level(user)
        new = self.db.execute(
            "INSERT INTO payments VALUES (?, ?, ?, ?, 'paid') ON CONFLICT (id)"
            " DO UPDATE SET state = 'paid' WHERE state IN ('open', 'closed')",
            (id, user, was, level)).rowcount
        if not new:
            return None
        self.look(user)
        self.publish()
        return self.level(user) > before

    def payment(self, id: str) -> sqlite3.Row | None:
        return self.db.execute(
            "SELECT * FROM payments WHERE id = ?", (id,)).fetchone()

    def close(self, id: str):
        self.db.execute(
            "UPDATE payments SET state = 'closed' WHERE id = ? AND state = 'open'",
            (id,))

    def refunded(self, id: str) -> bool:
        done = self.db.execute(
            "UPDATE payments SET state = 'refunded' WHERE id = ? AND state = 'paid'",
            (id,)).rowcount
        self.publish()
        return bool(done)

    def set_shape(self, user: int, shape: str) -> bool:
        if shape not in SHAPES or self.level(user) < 2:
            return False
        self.look(user)
        self.db.execute("UPDATE looks SET shape = ?, emoji_id = NULL"
                        " WHERE user_id = ?", (shape, user))
        self.publish()
        return True

    def set_removed(self, user: int, removed: bool):
        self.look(user)
        self.db.execute("UPDATE looks SET removed = ? WHERE user_id = ?",
                        (removed, user))
        self.publish()

    def ask_review(self, user: int, emoji: str | None, caption: str | None) -> int:
        self.db.execute("UPDATE reviews SET state = 'replaced'"
                        " WHERE user_id = ? AND state = 'waiting'", (user,))
        return self.db.execute(
            "INSERT INTO reviews (user_id, emoji_id, caption) VALUES (?, ?, ?)",
            (user, emoji, caption)).lastrowid

    def review(self, id: int, approve: bool) -> int | None:
        """Whose look it was; None when it was answered or replaced."""
        row = self.db.execute(
            "UPDATE reviews SET state = ? WHERE id = ? AND state = 'waiting'"
            " RETURNING user_id, emoji_id, caption",
            ("approved" if approve else "rejected", id)).fetchone()
        if row is None:
            return None
        if approve:
            self.look(row["user_id"])
            self.db.execute(
                "UPDATE looks SET emoji_id = coalesce(?, emoji_id),"
                " caption = coalesce(?, caption) WHERE user_id = ?",
                (row["emoji_id"], row["caption"], row["user_id"]))
            self.publish()
        return row["user_id"]

    def badges(self) -> list[dict]:
        out = []
        for look in self.db.execute(
                "SELECT * FROM looks WHERE NOT removed ORDER BY user_id").fetchall():
            level = self.level(look["user_id"])
            if level:
                own = level == 3
                out.append({
                    "userId": look["user_id"], "level": level,
                    "shape": look["shape"] if level > 1 else "seal",
                    "emojiId": look["emoji_id"] if own else None,
                    "caption": look["caption"] if own else None,
                })
        return out

    def publish(self):
        fresh = self.public.with_suffix(".new")
        fresh.write_text(json.dumps({"badges": self.badges()}, ensure_ascii=False),
                         encoding="utf-8")
        fresh.chmod(0o644)
        fresh.replace(self.public)


def emoji(name: str) -> str:
    id, plain = EMOJI[name]
    return f'<tg-emoji emoji-id="{id}">{plain}</tg-emoji>'


def price(table: dict, was: int, level: int) -> int:
    return table[level] - table[was]


def read_way(payload: str) -> tuple[int, int, int] | None:
    """`user:was:level` of an invoice, if it is one of ours."""
    try:
        user, was, level = map(int, payload.split(":"))
    except ValueError:
        return None
    return (user, was, level) if 0 <= was < level <= 3 else None


def may_pay(store: Store, payload: str, payer: int, stars: int) -> bool:
    way = read_way(payload)
    if way is None:
        return False
    user, was, level = way
    return (user == payer and store.level(user) == was
            and price(STARS, was, level) == stars)


def read_look(text: str, emoji: list[tuple[int, int, str]]):
    """The first custom emoji and the caption around the emoji, of one message.

    `emoji` is (offset, length, id) in UTF-16 units, as Telegram counts.
    """
    raw = text.encode("utf-16-le")
    for offset, length, _ in sorted(emoji, reverse=True):
        raw = raw[:offset * 2] + raw[(offset + length) * 2:]
    # Control and direction marks could disguise a caption or break its line.
    plain = "".join(
        " " if c.isspace() else c for c in raw.decode("utf-16-le", "ignore")
        if c.isspace() or c == "\u200d" or unicodedata.category(c)[0] != "C")
    return (min(emoji)[2] if emoji else None), " ".join(plain.split()) or None


class Crypto:
    """Crypto Pay (@CryptoBot): invoices in rubles, paid in any coin."""

    def __init__(self, token: str, session):
        self.token, self.session = token, session

    async def call(self, method: str, **args):
        async with self.session.post(
                f"https://pay.crypt.bot/api/{method}", json=args,
                headers={"Crypto-Pay-API-Token": self.token}) as answer:
            data = await answer.json()
        if not data.get("ok"):
            raise RuntimeError(f"Crypto Pay {method}: {data.get('error')}")
        return data["result"]

    async def invoice(self, rubles: int, title: str) -> tuple[str, str]:
        made = await self.call(
            "createInvoice", currency_type="fiat", fiat="RUB", amount=str(rubles),
            description=title, expires_in=INVOICE_LIVES, allow_comments=False)
        return f"crypto:{made['invoice_id']}", made["bot_invoice_url"]

    async def states(self, ids: list[str]) -> dict[str, str]:
        found = await self.call(
            "getInvoices", count=1000,
            invoice_ids=",".join(id.removeprefix("crypto:") for id in ids))
        return {f"crypto:{item['invoice_id']}": item["status"]
                for item in found["items"]}


def make_router(store: Store, crypto: Crypto | None):
    from aiogram import Bot, F, Router
    from aiogram.exceptions import TelegramAPIError, TelegramBadRequest
    from aiogram.filters import Command, CommandObject, CommandStart
    from aiogram.types import (CallbackQuery, FSInputFile, InlineKeyboardButton,
                               InlineKeyboardMarkup, LabeledPrice, Message,
                               PreCheckoutQuery)

    router = Router()
    router.message.filter(F.chat.type == "private")
    router.callback_query.filter(F.message.chat.type == "private")
    owner_only = F.from_user.id == OWNER

    # Telegram drops custom emoji while the account that made the bot has no
    # Premium. Nothing tells so but its answer to our own message, see `start`.
    premium = False

    def key(text: str, to: str, icon: str | None = None, style: str | None = None):
        look = {"style": style}
        if icon and premium:
            look["icon_custom_emoji_id"] = EMOJI[icon][0]
        elif icon:
            text = f"{EMOJI[icon][1]} {text}"
        look["url" if to.startswith("https://") else "callback_data"] = to
        return InlineKeyboardButton(text=text, **look)

    def keys(*rows):
        return InlineKeyboardMarkup(
            inline_keyboard=[[key(*button) for button in row] for row in rows])

    back = [("Назад", "menu", "back")]

    def menu(user: int):
        level, look = store.level(user), store.look(user)
        if level == 0:
            text = (f"{emoji('Star')} <b>Значок Qiro</b>\nЕго видят у вашего имени все, кто "
                    "пользуется Qiro.\n")
        else:
            text = (f"{emoji('Crown')} <b>Ваш уровень: {level}, "
                    f"«{LEVELS[level][0]}»</b>\n")
            if look["removed"]:
                text += f"{emoji('Warning')} Значок снят. Вопросы: /paysupport\n"
            elif level == 3 and look["caption"]:
                text += f"Подпись: {html.escape(look['caption'])}\n"
        more = [n for n in LEVELS if n > level]
        for n in more:
            text += (f"\n{emoji(LEVEL_EMOJI[n][1])} <b>{n}. {LEVELS[n][0]}</b>: "
                     f"{LEVELS[n][1]}")
        if level and more:
            text += "\n\nДоплачиваете только разницу."
        rows = [[(f"{n}. {LEVELS[n][0]}, {price(STARS, level, n)} ⭐", f"buy:{n}",
                  LEVEL_EMOJI[n][0], "primary" if n == 3 else None)]
                for n in more]
        if level >= 2:
            rows.append([("Выбрать форму", "shapes", "brush")])
        if level == 3:
            rows.append([("Свой эмодзи и подпись", "own", "smile")])
        return text, keys(*rows)

    async def tell(bot: Bot, user: int, text: str, markup=None):
        # The payment stands even when the person has blocked the bot.
        with suppress(TelegramAPIError):
            await bot.send_message(user, text, reply_markup=markup)

    async def show(query: CallbackQuery, text: str, markup=None):
        """In place of the pressed message, or after it when it is too old."""
        try:
            if query.message.photo:
                await query.message.edit_caption(caption=text, reply_markup=markup)
            else:
                await query.message.edit_text(text, reply_markup=markup)
        except (AttributeError, TelegramBadRequest) as error:
            if "message is not modified" not in str(error):  # a second press
                await query.message.answer(text, reply_markup=markup)

    async def count_payment(bot: Bot, id: str, user: int, was: int, level: int):
        raised = store.paid(id, user, was, level)
        if raised is None:
            return
        if raised:
            await tell(bot, user, f"{emoji('Party')} Оплата пришла, спасибо! "
                       "Значок появится в Qiro в течение нескольких минут.")
            await tell(bot, user, *menu(user))
        else:
            await tell(bot, user, "Оплата пришла, но этот уровень у вас уже есть. "
                       "Деньги вернёт разработчик, он уже получил сообщение.")
        note = "" if raised else "\n<b>Лишняя оплата, её нужно вернуть.</b>"
        await tell(bot, OWNER, f"Оплата: <code>{user}</code>, уровень {was} → {level}"
                   f"{note}\n<code>/refund {html.escape(id)}</code>")

    router.count_payment = count_payment

    @router.message(CommandStart())
    async def start(message: Message):
        nonlocal premium
        text, markup = menu(message.from_user.id)
        shown = await message.answer_photo(
            FSInputFile(Path(__file__).with_name("start.png")),
            caption=text, reply_markup=markup)
        premium = any(e.type == "custom_emoji" for e in shown.caption_entities or [])

    @router.message(Command("paysupport"))
    async def support(message: Message):
        await message.answer(
            "По оплате и возврату напишите разработчику: "
            "https://t.me/fame_kotik. "
            f"Ваш номер: <code>{message.from_user.id}</code>")

    @router.callback_query(F.data == "menu")
    async def to_menu(query: CallbackQuery):
        text, markup = menu(query.from_user.id)
        await show(query, text, markup)
        await query.answer()

    @router.callback_query(F.data.regexp(r"^buy:[123]$"))
    async def buy(query: CallbackQuery):
        level, was = int(query.data[4:]), store.level(query.from_user.id)
        if level <= was:
            return await query.answer("Этот уровень у вас уже есть")
        ways = [[(f"Telegram Stars, {price(STARS, was, level)}", f"stars:{level}",
                  "star", "primary")]]
        if crypto:
            ways.append([(f"Криптовалюта, {price(RUBLES, was, level)} ₽",
                          f"crypto:{level}", "coin")])
        await show(
            query, f"{emoji(LEVEL_EMOJI[level][1])} <b>{LEVELS[level][0]}</b>\n"
            f"{LEVELS[level][1]}\n\nКак оплатить?",
            keys(*ways, back))
        await query.answer()

    @router.callback_query(F.data.regexp(r"^stars:[123]$"))
    async def by_stars(query: CallbackQuery):
        user, level = query.from_user.id, int(query.data[6:])
        was = store.level(user)
        if level <= was:
            return await query.answer("Этот уровень у вас уже есть")
        await query.message.answer_invoice(
            title=f"Qiro: {LEVELS[level][0]}", description=LEVELS[level][1],
            payload=f"{user}:{was}:{level}", currency="XTR", provider_token="",
            prices=[LabeledPrice(label=LEVELS[level][0],
                                 amount=price(STARS, was, level))])
        await query.answer()

    @router.callback_query(F.data.regexp(r"^crypto:[123]$"))
    async def by_crypto(query: CallbackQuery):
        user, level = query.from_user.id, int(query.data[7:])
        was = store.level(user)
        if level <= was or crypto is None:
            return await query.answer("Этот способ сейчас недоступен")
        try:
            id, url = await crypto.invoice(
                price(RUBLES, was, level), f"Значок Qiro: {LEVELS[level][0]}")
        except Exception as error:
            log.warning("no crypto invoice: %s", error)
            return await query.answer("CryptoBot не ответил, попробуйте ещё раз",
                                      show_alert=True)
        store.open_invoice(id, user, was, level)
        await show(
            query, f"{emoji('Clock')} Счёт действует час. После оплаты бот напишет сам.",
            keys([("Оплатить в CryptoBot", url, "coin", "success")], back))
        await query.answer()

    @router.pre_checkout_query()
    async def check(query: PreCheckoutQuery):
        good = may_pay(store, query.invoice_payload, query.from_user.id,
                       query.total_amount)
        await query.answer(ok=good, error_message=None if good else
                           "Этот счёт устарел. Откройте /start и создайте новый.")

    @router.message(F.successful_payment)
    async def stars_came(message: Message, bot: Bot):
        payment = message.successful_payment
        way = read_way(payment.invoice_payload)
        if way is None:
            return log.error("a payment of no known invoice")
        await count_payment(bot, f"stars:{payment.telegram_payment_charge_id}", *way)

    @router.message(F.refunded_payment)
    async def stars_went(message: Message):
        store.refunded(f"stars:{message.refunded_payment.telegram_payment_charge_id}")

    @router.callback_query(F.data == "shapes")
    async def shapes(query: CallbackQuery):
        if store.level(query.from_user.id) < 2:
            return await query.answer("Формы открываются со второго уровня")
        names = [(f"{n}. {name}", f"shape:{id}")
                 for n, (id, name) in enumerate(SHAPES.items(), 1)]
        await query.message.answer_photo(
            FSInputFile(Path(__file__).with_name("shapes.png")),
            caption=f"{emoji('Palette')} Какую форму поставить?",
            reply_markup=keys(*(names[i:i + 2] for i in range(0, len(names), 2))))
        await query.answer()

    @router.callback_query(F.data.startswith("shape:"))
    async def shape(query: CallbackQuery):
        id = query.data[6:]
        done = store.set_shape(query.from_user.id, id)
        await query.answer(f"Готово: «{SHAPES[id]}»" if done else
                           "Формы открываются со второго уровня")

    @router.callback_query(F.data == "own")
    async def own(query: CallbackQuery):
        await show(
            query, f"{emoji('Write')} Пришлите одним сообщением премиум-эмодзи и подпись (до "
            f"{MAX_CAPTION} знаков). Можно только что-то одно: второе останется "
            "как было.\n\nПеред показом разработчик проверит, что подпись никого "
            "не обманывает и не оскорбляет.", keys(back))
        await query.answer()

    @router.callback_query(owner_only, F.data.regexp(r"^(ok|no):\d+$"))
    async def answer_review(query: CallbackQuery, bot: Bot):
        verdict, id = query.data.split(":")
        user = store.review(int(id), verdict == "ok")
        said = {None: "Уже неактуально"}.get(
            user, "Одобрено" if verdict == "ok" else "Отклонено")
        before = getattr(query.message, "html_text", "")  # none on an old message
        await show(query, f"{before}\n\n<b>{said}</b>")
        await query.answer(said)
        if user is not None:
            await tell(bot, user, f"{emoji('Yes')} Ваш вид значка одобрен."
                       if verdict == "ok" else f"{emoji('No')} Этот вид значка не подошёл. Пришлите другой.")

    def numbers(command: CommandObject, count: int) -> list[int] | None:
        with suppress(ValueError):
            found = [int(word) for word in (command.args or "").split()]
            if len(found) == count and found[0] > 0:
                return found
        return None

    @router.message(owner_only, Command("give"))
    async def give(message: Message, command: CommandObject):
        found = numbers(command, 2)
        if not found or found[1] not in LEVELS:
            return await message.answer("/give номер_пользователя уровень")
        user, level = found
        store.set_removed(user, False)
        store.paid(f"gift:{message.message_id}", user, 0, level)
        await message.answer(f"Уровень {store.level(user)}")

    @router.message(owner_only, Command("remove"))
    async def remove(message: Message, command: CommandObject):
        found = numbers(command, 1)
        if not found:
            return await message.answer("/remove номер_пользователя")
        store.set_removed(found[0], True)
        await message.answer("Значок снят. Вернуть: /give")

    @router.message(owner_only, Command("refund"))
    async def refund(message: Message, command: CommandObject, bot: Bot):
        id = (command.args or "").strip()
        row = store.payment(id)
        if row is None or row["state"] != "paid":
            return await message.answer("Такой оплаты нет или её уже вернули")
        if id.startswith("stars:"):
            try:
                await bot.refund_star_payment(row["user_id"], id.removeprefix("stars:"))
            except TelegramAPIError as error:
                return await message.answer(
                    f"Telegram не вернул звёзды: {html.escape(error.message)}")
        store.refunded(id)
        await message.answer(
            "Звёзды возвращены, уровень пересчитан." if id.startswith("stars:") else
            "Уровень пересчитан. Крипту отправьте человеку сами.")

    @router.message(F.text & ~F.text.startswith("/"))
    async def own_look(message: Message, bot: Bot):
        user = message.from_user
        if store.level(user.id) < 3:
            return await start(message)
        custom, caption = read_look(message.text, [
            (e.offset, e.length, e.custom_emoji_id)
            for e in message.entities or [] if e.type == "custom_emoji"])
        if caption and len(caption) > MAX_CAPTION:
            return await message.answer(
                f"Подпись длиннее {MAX_CAPTION} знаков: сейчас {len(caption)}.")
        if not custom and not caption:
            return await message.answer("Не вижу ни эмодзи, ни подписи.")
        id = store.ask_review(user.id, custom, caption)
        await message.answer(f"{emoji('Clock')} Отправлено на проверку, бот напишет ответ.")
        with suppress(TelegramAPIError):
            # As a sticker it is seen without Premium too.
            for sticker in await bot.get_custom_emoji_stickers([custom]) if custom else []:
                await bot.send_sticker(OWNER, sticker.file_id)
        await tell(bot, OWNER, f"Новый вид значка\n"
                   f"Эмодзи: {'выше' if custom else 'прежний'}\nПодпись: "
                   f"{html.escape(caption or 'прежняя')}\n\n"
                   f"{html.escape(user.full_name)}, <code>{user.id}</code>",
                   keys([("Одобрить", f"ok:{id}", "yes", "success"),
                         ("Отклонить", f"no:{id}", "no", "danger")]))

    @router.message()
    async def anything(message: Message):
        await start(message)

    return router


async def check_invoices(store: Store, crypto: Crypto, count_payment):
    """One round over the open crypto invoices."""
    ids = store.open_invoices()
    if not ids:
        return
    for id, state in (await crypto.states(ids)).items():
        row = store.payment(id)
        if row is None:
            continue
        if state == "paid":
            await count_payment(id, row["user_id"], row["was"], row["level"])
        elif state == "expired":
            store.close(id)


async def main(folder: Path):
    import aiohttp
    from aiogram import Bot, Dispatcher
    from aiogram.client.default import DefaultBotProperties
    from aiogram.types import BotCommand

    store = Store(folder)
    async with (
        Bot(os.environ["BOT_TOKEN"],
            default=DefaultBotProperties(parse_mode="HTML")) as bot,
        aiohttp.ClientSession(timeout=aiohttp.ClientTimeout(total=20)) as session,
    ):
        token = os.environ.get("CRYPTO_TOKEN")
        crypto = Crypto(token, session) if token else None
        router = make_router(store, crypto)
        dispatcher = Dispatcher()
        dispatcher.include_router(router)

        async def watch():
            while True:
                try:
                    await check_invoices(
                        store, crypto,
                        lambda *way: router.count_payment(bot, *way))
                except Exception as error:
                    log.warning("crypto invoices not checked: %s", error)
                await asyncio.sleep(CHECK_EVERY)

        watcher = asyncio.create_task(watch()) if crypto else None
        try:
            await bot.set_my_commands([
                BotCommand(command="start", description="Мой значок"),
                BotCommand(command="paysupport", description="Оплата и возврат"),
            ])
            await dispatcher.start_polling(bot)
        finally:
            if watcher:
                watcher.cancel()


if __name__ == "__main__":
    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(message)s")
    # Every update would be a line about who wrote to the bot.
    logging.getLogger("aiogram.event").setLevel(logging.WARNING)
    os.umask(0o077)
    asyncio.run(main(Path(sys.argv[1])))
