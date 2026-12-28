# MIT License - Copyright (c) 2026 eripum9

from urllib.parse import urljoin, urlparse

import requests
from PySide6.QtCore import QBuffer, QIODevice, Qt
from PySide6.QtGui import QImage, QImageReader

from amazon_domains import AMAZON_IMAGE_HOSTS


MAX_THUMBNAIL_BYTES = 2 * 1024 * 1024
MAX_THUMBNAIL_DIMENSION = 4096
MAX_THUMBNAIL_PIXELS = 12_000_000
MAX_THUMBNAIL_REDIRECTS = 3
ALLOWED_THUMBNAIL_CONTENT_TYPES = frozenset({"image/jpeg", "image/png", "image/webp"})
ALLOWED_THUMBNAIL_HOSTS = frozenset(
    {
        "cdn-images.dzcdn.net",
        "e-cdns-images.dzcdn.net",
        "is1-ssl.mzstatic.com",
        "is2-ssl.mzstatic.com",
        "is3-ssl.mzstatic.com",
        "is4-ssl.mzstatic.com",
        "is5-ssl.mzstatic.com",
        *AMAZON_IMAGE_HOSTS,
    }
)
REDIRECT_STATUS_CODES = frozenset({301, 302, 303, 307, 308})


def _trusted_thumbnail_url(url):
    parsed = urlparse(str(url or ""))
    try:
        port = parsed.port
    except ValueError:
        return False
    return bool(
        parsed.scheme.lower() == "https"
        and (parsed.hostname or "").lower() in ALLOWED_THUMBNAIL_HOSTS
        and port in (None, 443)
        and not parsed.username
        and not parsed.password
        and not parsed.fragment
    )


def _response_length(response):
    try:
        return int((response.headers or {}).get("Content-Length", 0) or 0)
    except (TypeError, ValueError):
        return 0


def _read_bounded(response, max_bytes):
    payload = bytearray()
    for chunk in response.iter_content(chunk_size=64 * 1024):
        if not chunk:
            continue
        payload.extend(chunk)
        if len(payload) > max_bytes:
            raise ValueError("Thumbnail exceeds the download limit")
    return bytes(payload)


def download_thumbnail(url, requester=requests.get):
    current = str(url or "")
    for redirect_count in range(MAX_THUMBNAIL_REDIRECTS + 1):
        if not _trusted_thumbnail_url(current):
            raise ValueError("Thumbnail URL is not from a trusted image host")
        response = requester(
            current,
            headers={"User-Agent": "AmazonMusicRPC/5"},
            timeout=(3, 5),
            stream=True,
            allow_redirects=False,
        )
        try:
            status = int(getattr(response, "status_code", 200) or 200)
            if status in REDIRECT_STATUS_CODES:
                location = (response.headers or {}).get("Location", "")
                if not location or redirect_count >= MAX_THUMBNAIL_REDIRECTS:
                    raise ValueError("Thumbnail redirected too many times")
                current = urljoin(current, location)
                continue
            response.raise_for_status()
            content_type = str((response.headers or {}).get("Content-Type", "")).split(";", 1)[0].strip().lower()
            if content_type not in ALLOWED_THUMBNAIL_CONTENT_TYPES:
                raise ValueError("Thumbnail content type is not allowed")
            if _response_length(response) > MAX_THUMBNAIL_BYTES:
                raise ValueError("Thumbnail exceeds the download limit")
            return _read_bounded(response, MAX_THUMBNAIL_BYTES)
        finally:
            response.close()
    raise ValueError("Thumbnail redirected too many times")


def decode_thumbnail(payload, size):
    if len(payload) > MAX_THUMBNAIL_BYTES:
        raise ValueError("Thumbnail exceeds the download limit")
    # Select a decoder before probing so Qt never tries unrelated image plugins.
    if payload.startswith(b"\x89PNG\r\n\x1a\n"):
        image_format = b"png"
    elif payload.startswith(b"\xff\xd8\xff"):
        image_format = b"jpeg"
    elif payload.startswith(b"RIFF") and payload[8:12] == b"WEBP":
        image_format = b"webp"
    else:
        raise ValueError("Thumbnail image format is not allowed")
    buffer = QBuffer()
    buffer.setData(payload)
    buffer.open(QIODevice.OpenModeFlag.ReadOnly)
    reader = QImageReader(buffer, image_format)
    reader.setAutoDetectImageFormat(False)
    dimensions = reader.size()
    width, height = dimensions.width(), dimensions.height()
    if not (1 <= width <= MAX_THUMBNAIL_DIMENSION and 1 <= height <= MAX_THUMBNAIL_DIMENSION):
        raise ValueError("Thumbnail dimensions are not allowed")
    if width * height > MAX_THUMBNAIL_PIXELS:
        raise ValueError("Thumbnail decoded pixel count is too large")
    size = int(size)
    if not 1 <= size <= MAX_THUMBNAIL_DIMENSION or size * size > MAX_THUMBNAIL_PIXELS:
        raise ValueError("Thumbnail output dimensions are not allowed")
    image = reader.read()
    if image.isNull() or image.size() != dimensions:
        raise ValueError("Thumbnail decoding failed")
    return image.scaled(
        size, size, Qt.AspectRatioMode.IgnoreAspectRatio, Qt.TransformationMode.SmoothTransformation
    ).convertToFormat(QImage.Format.Format_RGBA8888)


def load_thumbnail_image(url, size, requester=requests.get):
    return decode_thumbnail(download_thumbnail(url, requester=requester), size)
