#!/usr/bin/env python3
"""Download a mod from esport-racing.de (or any Simple Download Manager page).

The site's "Download Now" buttons point at
`https://esport-racing.de/?sdm_process_download=1&download_id=<id>` and serve
the file directly. This script finds that link on a mod page and downloads it,
sending browser-like headers (the host rejects bare scripted requests with
HTTP 403) and keeping the session cookies/LiteSpeed handshake alive.

Usage:
    python3 scripts/download_esr_mod.py https://esport-racing.de/vw-scirocco-mk1/
    python3 scripts/download_esr_mod.py https://esport-racing.de/vw-scirocco-mk1/ --output downloads
    python3 scripts/download_esr_mod.py --id 26944 --output downloads
    python3 scripts/download_esr_mod.py --list mod_urls.txt --output downloads

`--list` reads a text file with one mod page URL per line (blank lines and
lines starting with `#` are ignored) and downloads every mod it finds.
"""

from __future__ import annotations

import argparse
import http.cookiejar
import re
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

USER_AGENT = (
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) "
    "Chrome/131.0.0.0 Safari/537.36"
)
BASE_HEADERS = {
    "User-Agent": USER_AGENT,
    "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    "Accept-Language": "en-GB,en;q=0.9",
    "Connection": "keep-alive",
}
SDM_LINK_PATTERN = re.compile(
    r"href=[\"']([^\"']*sdm_process_download=1[^\"']*)[\"']", re.IGNORECASE
)
FILENAME_PATTERN = re.compile(r'filename\*?=(?:UTF-8\'\')?"?([^\";]+)"?', re.IGNORECASE)


class Client:
    """Browser-like HTTP client with a persistent cookie jar."""

    def __init__(self) -> None:
        self.cookies = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.cookies))

    def open(self, url: str, *, referer: str | None = None):
        headers = dict(BASE_HEADERS)
        if referer:
            headers["Referer"] = referer
        request = urllib.request.Request(url, headers=headers)
        last_error: Exception | None = None
        for attempt in range(3):
            try:
                return self.opener.open(request, timeout=120)
            except urllib.error.HTTPError as error:
                if error.code in {403, 429, 503} and attempt < 2:
                    last_error = error
                    time.sleep(1.5 * (attempt + 1))
                    continue
                raise
            except urllib.error.URLError as error:
                last_error = error
                time.sleep(1.5 * (attempt + 1))
        raise last_error  # pragma: no cover - the loop always raises or returns

    def page(self, url: str) -> str:
        with self.open(url) as response:
            return response.read().decode("utf-8", errors="replace")


def find_download_links(client: Client, page_url: str) -> list[str]:
    html = client.page(page_url)
    links = [urllib.parse.urljoin(page_url, match.strip()) for match in SDM_LINK_PATTERN.findall(html)]
    seen: set[str] = set()
    unique: list[str] = []
    for link in links:
        if link not in seen:
            seen.add(link)
            unique.append(link)
    return unique


def save_download(client: Client, link: str, referer: str, output_dir: Path) -> Path:
    with client.open(link, referer=referer) as response:
        disposition = response.headers.get("Content-Disposition", "")
        match = FILENAME_PATTERN.search(disposition)
        if match:
            filename = urllib.parse.unquote(match.group(1).strip())
        else:
            download_id = urllib.parse.parse_qs(urllib.parse.urlparse(link).query).get(
                "download_id", ["mod"]
            )[0]
            filename = f"esr_download_{download_id}.bin"

        output_path = output_dir / filename
        if output_path.exists():
            print(f"    already downloaded: {output_path.name}")
            return output_path

        print(f"    saving {output_path.name} ...")
        output_path.parent.mkdir(parents=True, exist_ok=True)
        total = response.headers.get("Content-Length")
        downloaded = 0
        with output_path.open("wb") as target:
            while True:
                chunk = response.read(256 * 1024)
                if not chunk:
                    break
                target.write(chunk)
                downloaded += len(chunk)
                if total:
                    print(
                        f"\r      {downloaded / (1024 * 1024):.1f} / "
                        f"{int(total) / (1024 * 1024):.1f} MB",
                        end="",
                    )
        print()
    return output_path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("page_url", nargs="?", help="Mod page URL, e.g. https://esport-racing.de/vw-scirocco-mk1/")
    parser.add_argument("--id", type=int, help="Download directly by Simple Download Manager id")
    parser.add_argument(
        "--list",
        type=Path,
        help="Text file with one mod page URL per line (blank lines and # comments ignored)",
    )
    parser.add_argument("--output", default="downloads", help="Folder for the downloaded file (default: ./downloads)")
    args = parser.parse_args()

    if not args.page_url and not args.id and not args.list:
        parser.error("provide a mod page URL, --id <download_id>, or --list <file>")

    output_dir = Path(args.output)
    output_dir.mkdir(parents=True, exist_ok=True)
    client = Client()

    pages: list[str] = []
    if args.list:
        for line in args.list.read_text(encoding="utf-8").splitlines():
            entry = line.strip()
            if entry and not entry.startswith("#"):
                pages.append(entry)
        if not pages:
            print(f"No URLs found in {args.list}.")
            return 1
        print(f"Loaded {len(pages)} mod page(s) from {args.list}.")
    if args.page_url:
        pages.append(args.page_url)

    links: list[str] = []
    referer = pages[0] if pages else "https://esport-racing.de/"
    for page in pages:
        print(f"\nReading {page} ...")
        try:
            found = find_download_links(client, page)
        except Exception as error:  # keep going through the rest of the list
            print(f"  failed to read the page: {error}")
            continue
        if not found:
            print("  no download link found on the page.")
            continue
        print(f"  found {len(found)} download link(s).")
        links.extend(found)
    if args.id:
        links = [f"https://esport-racing.de/?sdm_process_download=1&download_id={args.id}"]
        referer = referer or "https://esport-racing.de/"

    if not links:
        print("Nothing to download.")
        return 1

    saved_files: list[Path] = []
    for index, link in enumerate(links, start=1):
        print(f"\n[{index}/{len(links)}] {link}")
        try:
            saved_files.append(save_download(client, link, referer, output_dir))
        except Exception as error:
            print(f"  download failed: {error}")
    for saved in saved_files:
        print(f"    done: {saved}")

    print("Note: RAR archives need an external tool (e.g. `unrar x`) to extract.")
    return 0 if saved_files else 1


if __name__ == "__main__":
    raise SystemExit(main())
