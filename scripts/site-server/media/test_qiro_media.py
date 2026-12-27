"""python3 scripts/site-server/media/test_qiro_media.py"""

import unittest

import qiro_media as media


class Links(unittest.TestCase):
    def test_only_plain_addresses_of_known_sites_pass(self):
        for link in (
            "https://www.tiktok.com/@a/video/1",
            "https://vm.tiktok.com/abc/",
            "https://youtu.be/abc?t=1",
            "http://instagram.com/reel/abc",
        ):
            self.assertEqual(media.clean_link(link), link)
        for link in (
            "http://127.0.0.1/",
            "https://tiktok.com.evil.example/",
            "https://eviltiktok.com/",
            "https://tiktok.com@evil.example/",
            "https://a@tiktok.com/",
            "https://tiktok.com:8080/",
            "https://tiktok.com:x/",
            "file:///etc/passwd",
            "https://tiktok.com/ --exec x",
            "--exec",
            "",
            None,
            5,
        ):
            self.assertIsNone(media.clean_link(link), link)

    def test_the_link_is_never_an_option(self):
        args = media.command("https://youtu.be/a", "video", 720)
        self.assertEqual(args[-2:], ["--", "https://youtu.be/a"])
        self.assertIn("vcodec:h264,res:720,acodec:aac", args)
        self.assertNotIn("generic", " ".join(args))

    def test_errors_are_named(self):
        self.assertEqual(media.error_code("ERROR: use --cookies, not logged-in"), "login_required")
        self.assertEqual(media.error_code("ERROR: boom"), "failed")

    def test_a_name_loses_only_its_number(self):
        for name in ("1 Me at the zoo.mp4", "02 Me at the zoo.mp4"):
            self.assertEqual(media.shown_name(name), "Me at the zoo.mp4")
        self.assertEqual(media.shown_name("1 7 days.mp4"), "7 days.mp4")


if __name__ == "__main__":
    unittest.main()
