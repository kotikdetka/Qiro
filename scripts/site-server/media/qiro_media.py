"""Videos and sound by link for Qiro: https://qirogram.com/api/v1/downloads.

POST /api/v1/downloads  {"url", "media": "video"|"audio", "height": 0|360..1080}
    -> 202 {"id", "status"}
GET  /api/v1/downloads/<id>          waits for the end, 20 s at most
    -> 200 {"id", "status": "queued"|"running"|"ready"|"failed", "files", "error"}
GET  /api/v1/downloads/<id>/files/<n>

nginx passes requests to the Unix socket and limits them per address. Links
come in the body and are never logged; files live for KEEP seconds.
"""

import http.server
import json
import mimetypes
import os
import re
import secrets
import shutil
import signal
import socketserver
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.parse import urlsplit

PREFIX = "/api/v1/downloads"
AT_ONCE = 2
MAX_JOBS = 40  # held at once, finished ones too
MAX_WAITING = 10
MAX_FILES = 10
MAX_BYTES = 500 * 1024 * 1024
MAX_SECONDS = 60 * 60
RUN_FOR = 280
KEEP = 15 * 60
HEIGHTS = {0, 360, 480, 720, 1080}

# Also in the client (`src/link_media.rs`): the sites a link may be of.
HOSTS = (
    "tiktok.com", "instagram.com", "youtube.com", "youtu.be", "x.com",
    "twitter.com", "vk.com", "vk.ru", "vkvideo.ru", "pinterest.com", "pin.it",
    "soundcloud.com", "twitch.tv",
)
# yt-dlp's readers of those sites. Its "generic" one opens any address, so
# it must stay off this list.
READERS = (
    "TikTok.*,vm.tiktok,Instagram.*,youtube.*,twitter.*,vk.*,Pinterest.*,"
    "soundcloud.*,twitch.*"
)
# What yt-dlp says -> the client's error code.
ERRORS = (
    ("does not pass filter", "too_large"),
    ("larger than max-filesize", "too_large"),
    ("File too large", "too_large"),
    ("empty media response", "login_required"),
    ("login", "login_required"),
    ("logged-in", "login_required"),
    ("authentication", "login_required"),
    ("Sign in", "login_required"),
    ("private", "login_required"),
    ("Unsupported URL", "unsupported_url"),
    ("No suitable extractor", "unsupported_url"),
    ("No video", "no_media"),
    ("no video", "no_media"),
)


def clean_link(link):
    """The link when it is a web address of a known site, else None."""
    if not isinstance(link, str) or len(link) > 2000 or re.search(r"[\s\x00-\x1f]", link):
        return None
    try:
        parts = urlsplit(link)
        port = parts.port
    except ValueError:
        return None
    host = (parts.hostname or "").lower()
    known = any(host == site or host.endswith("." + site) for site in HOSTS)
    plain = parts.scheme in ("http", "https") and port is None and "@" not in parts.netloc
    return link if known and plain else None


def command(link, media, height):
    args = [
        sys.executable, "-m", "yt_dlp", "--ignore-config", "--no-playlist",
        "--playlist-items", f"1:{MAX_FILES}", "--use-extractors", READERS,
        "--no-progress", "--no-warnings", "--no-cache-dir", "--no-mtime",
        "--socket-timeout", "20", "--retries", "3", "--js-runtimes", "node",
        "--max-filesize", str(MAX_BYTES),
        "--match-filters", f"!is_live & duration<=?{MAX_SECONDS}",
        "--output", "%(playlist_index|1)02d %(title).80B.%(ext)s",
    ]
    if media == "audio":
        args += ["--format", "ba/b", "--extract-audio", "--audio-format", "m4a", "--add-metadata"]
    else:
        # H.264 first: Telegram plays it everywhere. `res` is the short side.
        best = f"res:{height}" if height else "res"
        args += [
            "--format", "bv*+ba/b", "--format-sort", f"vcodec:h264,{best},acodec:aac",
            "--merge-output-format", "mp4", "--remux-video", "mp4",
        ]
    return args + ["--", link]


def shown_name(name):
    """A file's name without the number that keeps an album in order."""
    return re.sub(r"^\d+ ", "", name, count=1)


def error_code(said):
    for words, code in ERRORS:
        if words in said:
            return code
    return "failed"


class Job:
    def __init__(self, link, media, height, root):
        self.id = secrets.token_hex(16)
        self.link, self.media, self.height = link, media, height
        self.dir = root / self.id
        self.status = "queued"
        self.error = None
        self.files = []
        self.made = time.monotonic()
        self.over = threading.Event()

    def end(self, status, error=None):
        self.error = error
        self.status = status
        self.over.set()

    def run(self):
        self.status = "running"
        try:
            self.download()
        except Exception as error:  # a worker must always end its job
            print(f"job failed: {type(error).__name__}", file=sys.stderr, flush=True)
            self.end("failed", "failed")

    def download(self):
        self.dir.mkdir(mode=0o700)
        process = subprocess.Popen(
            command(self.link, self.media, self.height),
            cwd=self.dir, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, start_new_session=True,
        )
        try:
            said = process.communicate(timeout=RUN_FOR)[0].decode("utf-8", "replace")
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)  # its ffmpeg too
            process.communicate()
            return self.end("failed", "timeout")
        found = sorted(p for p in self.dir.iterdir() if p.is_file() and p.suffix != ".part")
        self.files = [p for p in found if 0 < p.stat().st_size <= MAX_BYTES][:MAX_FILES]
        if self.files:
            return self.end("ready")
        code = error_code(said)
        # A video over the limits is skipped without an error.
        self.end("failed", "too_large" if code == "failed" and process.returncode == 0 else code)

    def answer(self):
        status = self.status
        return {
            "id": self.id,
            "status": status,
            "error": self.error,
            "files": [
                {
                    "name": shown_name(path.name),
                    "size": path.stat().st_size,
                    "type": mimetypes.guess_type(path.name)[0] or "application/octet-stream",
                }
                for path in (self.files if status == "ready" else [])
            ],
        }


class Jobs:
    def __init__(self, root):
        self.root = root
        self.lock = threading.Lock()
        self.jobs = {}
        self.pool = ThreadPoolExecutor(AT_ONCE)

    def sweep(self):
        """Forget the finished jobs past their time, files included."""
        now = time.monotonic()
        with self.lock:
            old = [j for j in self.jobs.values() if j.over.is_set() and now - j.made > KEEP]
            for job in old:
                del self.jobs[job.id]
        for job in old:
            shutil.rmtree(job.dir, ignore_errors=True)

    def start(self, link, media, height):
        """The new job, or None while the service is full."""
        self.sweep()
        with self.lock:
            waiting = sum(j.status == "queued" for j in self.jobs.values())
            if waiting >= MAX_WAITING or len(self.jobs) >= MAX_JOBS:
                return None
            job = Job(link, media, height, self.root)
            self.jobs[job.id] = job
        self.pool.submit(job.run)
        return job

    def get(self, key):
        with self.lock:
            return self.jobs.get(key)


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    timeout = 60
    jobs = None

    def log_message(self, *_):
        pass  # nothing about who downloads what

    def address_string(self):
        return "-"  # a Unix socket has no address

    def reply(self, status, body):
        data = json.dumps(body, ensure_ascii=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        self.close_connection = True
        try:
            length = int(self.headers.get("Content-Length", ""))
        except ValueError:
            length = -1
        if self.path != PREFIX or not 0 < length <= 4096:
            return self.reply(400, {"error": "bad_request"})
        try:
            asked = json.loads(self.rfile.read(length))
            link, media = asked["url"], asked.get("media", "video")
            height = asked.get("height", 0)
        except (ValueError, KeyError, TypeError, AttributeError):
            return self.reply(400, {"error": "bad_request"})
        if media not in ("video", "audio") or type(height) is not int or height not in HEIGHTS:
            return self.reply(400, {"error": "bad_request"})
        link = clean_link(link)
        if link is None:
            return self.reply(400, {"error": "unsupported_url"})
        job = self.jobs.start(link, media, height)
        if job is None:
            return self.reply(429, {"error": "busy"})
        self.reply(202, {"id": job.id, "status": "queued"})

    def do_GET(self):
        match = re.fullmatch(PREFIX + r"/([0-9a-f]{32})(?:/files/(\d{1,2}))?", self.path)
        job = match and self.jobs.get(match[1])
        if not job:
            return self.reply(404, {"error": "not_found"})
        if match[2] is None:
            job.over.wait(20)
            return self.reply(200, job.answer())
        number = int(match[2])
        if job.status != "ready" or number >= len(job.files):
            return self.reply(404, {"error": "not_found"})
        try:
            file = job.files[number].open("rb")
        except OSError:
            return self.reply(404, {"error": "not_found"})
        with file:
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(os.fstat(file.fileno()).st_size))
            self.end_headers()
            shutil.copyfileobj(file, self.wfile, 256 * 1024)


def main():
    socket_path, root = Path(sys.argv[1]), Path(sys.argv[2])
    # Jobs do not outlive the service: what an earlier run left goes.
    for left in root.iterdir():
        if re.fullmatch(r"[0-9a-f]{32}", left.name):
            shutil.rmtree(left, ignore_errors=True)
    socket_path.unlink(missing_ok=True)
    Handler.jobs = jobs = Jobs(root)

    class Server(socketserver.ThreadingMixIn, socketserver.UnixStreamServer):
        daemon_threads = True
        request_queue_size = 64

        def handle_error(self, *_):
            pass  # a reader that went away

    def sweeper():
        while True:
            time.sleep(60)
            jobs.sweep()

    threading.Thread(target=sweeper, daemon=True).start()
    with Server(str(socket_path), Handler) as server:
        socket_path.chmod(0o666)  # nginx runs as another user
        server.serve_forever()


if __name__ == "__main__":
    main()
