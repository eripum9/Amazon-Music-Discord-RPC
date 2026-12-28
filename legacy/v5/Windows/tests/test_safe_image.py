# MIT License - Copyright (c) 2026 eripum9

import pytest
from PySide6.QtCore import QBuffer, QIODevice, QSize
from PySide6.QtGui import QImage

import safe_image


class FakeResponse:
    def __init__(self, payload=b"", status=200, headers=None):
        self.payload = payload
        self.status_code = status
        self.headers = headers or {}
        self.closed = False

    def raise_for_status(self):
        if self.status_code >= 400:
            raise RuntimeError(f"HTTP {self.status_code}")

    def iter_content(self, chunk_size):
        for offset in range(0, len(self.payload), chunk_size):
            yield self.payload[offset:offset + chunk_size]

    def close(self):
        self.closed = True


def _image_bytes(image_format="PNG", size=(16, 16)):
    output = QBuffer()
    output.open(QIODevice.OpenModeFlag.WriteOnly)
    image = QImage(*size, QImage.Format.Format_RGB32)
    image.fill(0xFFFF0000)
    assert image.save(output, image_format)
    return bytes(output.data())


def test_thumbnail_download_revalidates_redirect_and_limits_bytes():
    payload = _image_bytes("JPEG")
    redirect = FakeResponse(status=302, headers={"Location": "https://is1-ssl.mzstatic.com/art.jpg"})
    image = FakeResponse(payload, headers={"Content-Type": "image/jpeg", "Content-Length": str(len(payload))})
    responses = iter((redirect, image))

    downloaded = safe_image.download_thumbnail(
        "https://cdn-images.dzcdn.net/start.jpg",
        requester=lambda *args, **kwargs: next(responses),
    )
    assert downloaded == payload
    assert redirect.closed and image.closed

    bad_redirect = FakeResponse(status=302, headers={"Location": "https://127.0.0.1/private.png"})
    with pytest.raises(ValueError, match="trusted image host"):
        safe_image.download_thumbnail(
            "https://cdn-images.dzcdn.net/start.jpg",
            requester=lambda *args, **kwargs: bad_redirect,
        )

    oversized = FakeResponse(
        b"x",
        headers={"Content-Type": "image/png", "Content-Length": str(safe_image.MAX_THUMBNAIL_BYTES + 1)},
    )
    with pytest.raises(ValueError, match="download limit"):
        safe_image.download_thumbnail(
            "https://cdn-images.dzcdn.net/start.png",
            requester=lambda *args, **kwargs: oversized,
        )


@pytest.mark.parametrize("image_format", ["PNG", "JPEG", "WEBP"])
def test_thumbnail_decoder_returns_rgba(image_format):
    decoded = safe_image.decode_thumbnail(_image_bytes(image_format, (32, 24)), 12)
    assert decoded.size() == QSize(12, 12)
    assert decoded.format() == QImage.Format.Format_RGBA8888
    assert decoded.pixelColor(0, 0).red() > 240


def test_thumbnail_decoder_restricts_format_dimensions_and_pixels(monkeypatch):
    with pytest.raises(ValueError, match="format"):
        safe_image.decode_thumbnail(_image_bytes("BMP"), 12)
    with pytest.raises(ValueError, match="format"):
        safe_image.decode_thumbnail(b"II*\x00", 12)
    with pytest.raises(ValueError, match="download limit"):
        safe_image.decode_thumbnail(b"x" * (safe_image.MAX_THUMBNAIL_BYTES + 1), 12)

    monkeypatch.setattr(safe_image, "MAX_THUMBNAIL_DIMENSION", 20)
    with pytest.raises(ValueError, match="dimensions"):
        safe_image.decode_thumbnail(_image_bytes("PNG", (21, 10)), 12)

    monkeypatch.setattr(safe_image, "MAX_THUMBNAIL_DIMENSION", 100)
    monkeypatch.setattr(safe_image, "MAX_THUMBNAIL_PIXELS", 100)
    with pytest.raises(ValueError, match="pixel count"):
        safe_image.decode_thumbnail(_image_bytes("PNG", (11, 10)), 12)
