"""python3 scripts/site-server/badges/test_qiro_badges.py"""

import asyncio
import json
import tempfile
import unittest
from pathlib import Path

import qiro_badges as badges


class Badges(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.store = badges.Store(Path(folder.name))
        self.addCleanup(lambda: self.store.db.close())

    def listed(self):
        return json.loads(self.store.public.read_text(encoding="utf-8"))["badges"]

    def test_a_payment_counts_once_and_a_refund_takes_back_its_step(self):
        store = self.store
        self.assertEqual(self.listed(), [])
        self.assertTrue(store.paid("stars:a", 7, 0, 1))
        self.assertIsNone(store.paid("stars:a", 7, 0, 1))
        self.assertTrue(store.paid("stars:b", 7, 1, 3))
        self.assertEqual(self.listed()[0]["level"], 3)
        self.assertTrue(store.refunded("stars:b"))
        self.assertFalse(store.refunded("stars:b"))
        self.assertIsNone(store.paid("stars:b", 7, 1, 3), "a refund is final")
        self.assertEqual(store.level(7), 1)
        self.assertIs(store.paid("stars:c", 7, 0, 1), False, "paid twice")
        store.refunded("stars:c")
        store.refunded("stars:a")
        self.assertEqual(self.listed(), [])

    def test_an_upgrade_costs_the_difference_and_only_the_buyer_pays(self):
        store = self.store
        store.paid("stars:a", 7, 0, 1)
        self.assertEqual(badges.price(badges.STARS, 1, 3), 249)
        self.assertTrue(badges.may_pay(store, "7:1:3", 7, 249))
        for payload, payer, stars in (
            ("7:1:3", 8, 249), ("7:1:3", 7, 1), ("7:0:1", 7, 249),
            ("7:3:1", 7, -249), ("7:1:9", 7, 249), ("x", 7, 249), ("", 7, 0),
        ):
            self.assertFalse(badges.may_pay(store, payload, payer, stars), payload)

    def test_the_look_follows_the_level(self):
        store = self.store
        store.paid("stars:a", 7, 0, 1)
        self.assertFalse(store.set_shape(7, "comb"))
        store.paid("stars:b", 7, 1, 2)
        self.assertFalse(store.set_shape(7, "evil"))
        self.assertTrue(store.set_shape(7, "comb"))
        store.paid("stars:c", 7, 2, 3)
        old = store.ask_review(7, None, "one")
        new = store.ask_review(7, "55", "two")
        self.assertIsNone(self.listed()[0]["caption"], "not shown before approval")
        self.assertIsNone(store.review(old, True))
        self.assertEqual(store.review(new, True), 7)
        self.assertIsNone(store.review(new, False), "answered once")
        self.assertEqual(self.listed(), [{
            "userId": 7, "level": 3, "shape": "comb",
            "emojiId": "55", "caption": "two"}])
        store.refunded("stars:c")
        self.assertIsNone(self.listed()[0]["caption"])
        store.set_removed(7, True)
        self.assertEqual(self.listed(), [])

    def test_crypto_invoices_are_counted_when_paid_and_dropped_when_late(self):
        store, came = self.store, []
        store.open_invoice("crypto:1", 7, 0, 1)
        store.open_invoice("crypto:2", 8, 0, 2)
        store.open_invoice("crypto:3", 9, 0, 3)

        class Pay:
            async def states(self, ids):
                self.asked = ids
                return {"crypto:1": "paid", "crypto:2": "expired",
                        "crypto:3": "active", "crypto:4": "paid"}

        async def count(*way):
            came.append(way)
            store.paid(*way)

        pay = Pay()
        asyncio.run(badges.check_invoices(store, pay, count))
        self.assertEqual(came, [("crypto:1", 7, 0, 1)])
        self.assertEqual(store.open_invoices(), ["crypto:3"])

    def test_a_message_gives_the_emoji_and_the_caption(self):
        read = badges.read_look
        self.assertEqual(read("😀 Привет\nмир", [(0, 2, "5")]), ("5", "Привет мир"))
        self.assertEqual(read("😀a😀", [(0, 2, "5"), (3, 2, "6")]), ("5", "a"))
        self.assertEqual(read("a\u202eb\x00c", []), (None, "abc"))
        self.assertEqual(read("\u200b", []), (None, None))


class Bot(unittest.IsolatedAsyncioTestCase):
    """The real router, fed with updates; what it sends is written down."""

    async def asyncSetUp(self):
        from aiogram import Bot as TelegramBot, Dispatcher
        from aiogram.client.default import DefaultBotProperties
        from aiogram.client.session.base import BaseSession
        from aiogram.types import Chat, Message, MessageEntity

        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.store = badges.Store(Path(folder.name))
        self.addCleanup(lambda: self.store.db.close())
        self.sent = sent = []
        self.premium = False
        case = self

        class Wire(BaseSession):
            async def close(self):
                pass

            async def make_request(self, bot, method, timeout=None):
                sent.append(method)
                if type(method).__name__ == "SendPhoto":
                    return Message(
                        message_id=1, date=1, chat=Chat(id=1, type="private"),
                        caption_entities=[MessageEntity(
                            type="custom_emoji", offset=0, length=1,
                            custom_emoji_id="5")] if case.premium else None)
                return [] if "Stickers" in type(method).__name__ else True

            async def stream_content(self, *args, **kwargs):
                yield b""

        class Pay:
            async def invoice(self, rubles, title):
                return f"crypto:{rubles}", "https://t.me/CryptoBot?start=x"

        self.bot = TelegramBot("1:test", session=Wire(),
                               default=DefaultBotProperties(parse_mode="HTML"))
        self.dispatcher = Dispatcher()
        self.dispatcher.include_router(badges.make_router(self.store, Pay()))
        self.update = 0

    async def feed(self, kind, user, **fields):
        self.update += 1
        person = {"id": user, "is_bot": False, "first_name": "A<b>"}
        chat = {"id": user, "type": "private"}
        about = {"message_id": self.update, "date": 1, "chat": chat}
        body = {
            "message": {**about, "from": person, **fields},
            "callback_query": {"id": "1", "from": person, "chat_instance": "1",
                               "message": {**about, "text": "x"}, **fields},
            "pre_checkout_query": {"id": "1", "from": person,
                                   "currency": "XTR", **fields},
        }[kind]
        self.sent.clear()
        await self.dispatcher.feed_raw_update(
            self.bot, {"update_id": self.update, kind: body})
        return list(self.sent)

    async def command(self, user, text):
        name = text.split()[0]
        return await self.feed("message", user, text=text, entities=[
            {"type": "bot_command", "offset": 0, "length": len(name)}])

    async def test_from_the_menu_to_an_approved_look(self):
        shown = await self.command(7, "/start")
        self.assertIn("249 ⭐", str(shown[0].reply_markup))
        self.assertEqual(Path(shown[0].photo.path).name, "start.png")
        self.assertTrue(Path(shown[0].photo.path).is_file())
        shown = await self.feed("callback_query", 7, data="buy:3")
        self.assertEqual(type(shown[0]).__name__, "EditMessageText")
        self.assertIn("600 ₽", str(shown[0].reply_markup))
        bill = (await self.feed("callback_query", 7, data="stars:3"))[0]
        self.assertEqual((bill.currency, bill.prices[0].amount), ("XTR", 498))
        asked = {"invoice_payload": bill.payload, "total_amount": 498}
        self.assertTrue((await self.feed("pre_checkout_query", 7, **asked))[0].ok)
        self.assertFalse((await self.feed("pre_checkout_query", 8, **asked))[0].ok)
        paid = await self.feed("message", 7, successful_payment={
            **asked, "currency": "XTR", "telegram_payment_charge_id": "c",
            "provider_payment_charge_id": ""})
        self.assertEqual([m.chat_id for m in paid], [7, 7, badges.OWNER])
        self.assertEqual(self.store.level(7), 3)

        asked = await self.feed("message", 7, text="😀 <hi>", entities=[
            {"type": "custom_emoji", "offset": 0, "length": 2,
             "custom_emoji_id": "55"}])
        self.assertIn("&lt;hi&gt;", asked[-1].text)
        await self.feed("callback_query", 7, data="ok:1")
        self.assertIsNone(self.store.badges()[0]["caption"], "not the owner")
        await self.feed("callback_query", badges.OWNER, data="ok:1")
        self.assertEqual(self.store.badges()[0]["caption"], "<hi>")

        await self.command(7, "/refund stars:c")
        self.assertEqual(self.store.level(7), 3, "not the owner")
        back = await self.command(badges.OWNER, "/refund stars:c")
        self.assertEqual(back[0].telegram_payment_charge_id, "c")
        self.assertEqual(self.store.level(7), 0)

    async def test_buttons_carry_custom_emoji_once_telegram_keeps_them(self):
        async def first_button():
            shown = (await self.command(7, "/start"))[0]
            self.assertIn("<tg-emoji", shown.caption)
            return shown.reply_markup.inline_keyboard[0][0]

        for self.premium, icon in ((True, False), (False, True), (False, False)):
            button = await first_button()  # drawn by what the last answer told
            self.assertEqual(bool(button.icon_custom_emoji_id), icon)
            self.assertEqual(button.text.startswith("✅"), not icon)

    async def test_the_picture_stays_when_its_menu_is_pressed(self):
        shown = await self.feed("callback_query", 7, data="buy:1", message={
            "message_id": 1, "date": 1, "chat": {"id": 7, "type": "private"},
            "photo": [{"file_id": "a", "file_unique_id": "a",
                       "width": 1, "height": 1}]})
        self.assertEqual(type(shown[0]).__name__, "EditMessageCaption")

    async def test_crypto_and_the_owner_commands(self):
        await self.feed("callback_query", 7, data="crypto:2")
        self.assertEqual(self.store.open_invoices(), ["crypto:450"])
        await self.command(8, "/give 8 3")
        self.assertEqual(self.store.level(8), 0)
        await self.command(badges.OWNER, "/give 8 2")
        shown = await self.feed("callback_query", 8, data="shapes")
        self.assertEqual(str(shown[0].reply_markup).count("shape:"), 8)
        await self.feed("callback_query", 8, data="shape:shield")
        self.assertEqual(self.store.badges()[0]["shape"], "shield")
        await self.command(badges.OWNER, "/remove 8")
        self.assertEqual(self.store.badges(), [])


if __name__ == "__main__":
    unittest.main()
