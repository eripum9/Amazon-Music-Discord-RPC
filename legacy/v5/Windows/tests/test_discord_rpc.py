# MIT License - Copyright (c) 2026 eripum9

import asyncio
import json
import struct
import threading

import pytest
from pypresence.exceptions import InvalidID, InvalidPipe

import discord_rpc
from discord_rpc import DiscordRPC, _button_signature, _discord_asset_text


class FakePresence:
    def __init__(self):
        self.calls = []

    def update(self, payload_override=None):
        self.calls.append(("update", payload_override))
        return {"ok": True}

    def clear(self):
        self.calls.append(("clear", None))

    def close(self):
        self.calls.append(("close", None))


def make_rpc(fake):
    rpc = DiscordRPC.__new__(DiscordRPC)
    rpc.client_id = "client"
    rpc.rpc = fake
    rpc.connected = True
    rpc._last_track_key = None
    rpc._last_button_signature = None
    rpc._backoff = 3
    rpc._next_retry = 0
    rpc._closed = False
    rpc._shutdown_lock = threading.Lock()
    return rpc


class HandshakePresence:
    def __init__(self, available=None, response=None):
        self.pipe = None
        self.client_id = "client"
        self.response_timeout = 1
        self._events_on = False
        self.available = available
        self.response = response if response is not None else {"evt": "READY"}
        self.paths = []
        self.sent = []
        self.closed = False

    async def create_reader_writer(self, path):
        self.paths.append(path)
        if not path.endswith(f"-{self.available}"):
            raise InvalidPipe
        self.sock_reader = asyncio.StreamReader()
        data = json.dumps(self.response).encode()
        self.sock_reader.feed_data(struct.pack("<ii", 1, len(data)) + data)
        self.sock_writer = self

    def send_data(self, opcode, data):
        self.sent.append((opcode, data))

    def close(self):
        self.closed = True


def test_handshake_connects_to_later_pipe_without_filesystem_exists():
    presence = HandshakePresence(available=1)
    asyncio.run(discord_rpc.WindowsPresence.handshake(presence))
    assert presence.paths == [r"\\.\pipe\discord-ipc-0", r"\\.\pipe\discord-ipc-1"]
    assert presence.sent == [(0, {"v": 1, "client_id": "client"})]


def test_handshake_reports_no_available_pipe_without_claiming_discord_is_missing():
    presence = HandshakePresence()
    with pytest.raises(RuntimeError, match="No Discord IPC pipe was available"):
        asyncio.run(discord_rpc.WindowsPresence.handshake(presence))
    assert len(presence.paths) == 10
    assert not presence.sent


def test_handshake_does_not_hide_access_errors():
    presence = HandshakePresence()

    async def denied(_path):
        raise PermissionError("access denied")

    presence.create_reader_writer = denied
    with pytest.raises(PermissionError, match="access denied"):
        asyncio.run(discord_rpc.WindowsPresence.handshake(presence))


def test_handshake_preserves_invalid_client_rejection_and_closes_pipe():
    presence = HandshakePresence(available=0, response={"code": 4000, "message": "Invalid Client ID"})
    with pytest.raises(InvalidID):
        asyncio.run(discord_rpc.WindowsPresence.handshake(presence))
    assert presence.closed


def test_handshake_does_not_accept_a_non_ready_response():
    presence = HandshakePresence(available=0, response={"evt": "ERROR"})
    with pytest.raises(InvalidPipe):
        asyncio.run(discord_rpc.WindowsPresence.handshake(presence))
    assert presence.closed


def test_discord_rpc_uses_windows_presence_and_connects(monkeypatch):
    presence = FakePresence()
    presence.connect = lambda: presence.calls.append(("connect", None))
    monkeypatch.setattr(discord_rpc, "WindowsPresence", lambda client_id: presence)
    rpc = DiscordRPC("client")
    rpc.connect()
    assert rpc.connected
    assert presence.calls == [("connect", None)]


def test_asset_text_handles_one_letter_album_and_track():
    assert _discord_asset_text("Z", "Off the Record") == "Album: Z"
    assert _discord_asset_text("", "A") == "Track: A"
    assert _discord_asset_text("Wolf", "IFHY") == "Wolf"
    assert len(_discord_asset_text("Z", "Off the Record")) >= 2


def test_button_url_changes_clear_presence(monkeypatch):
    monkeypatch.setattr(discord_rpc.time, "sleep", lambda _: None)
    fake = FakePresence()
    rpc = make_rpc(fake)
    rpc.update("Song A", "Artist", buttons=[{"label": "Listen on Amazon Music", "url": "https://music.amazon.com/tracks/a"}])
    rpc.update("Song B", "Artist", buttons=[{"label": "Listen on Amazon Music", "url": "https://music.amazon.com/tracks/b"}])
    rpc.update("Song C", "Artist")
    assert _button_signature([{"label": "A", "url": "1"}]) != _button_signature([{"label": "A", "url": "2"}])
    assert [call[0] for call in fake.calls] == ["update", "clear", "update", "clear", "update"]
    assert fake.calls[-1][1]["args"]["activity"]["buttons"] == []


def _activity_for(status_display, title="Song", artist="Artist", album_name="Album"):
    fake = FakePresence()
    rpc = make_rpc(fake)
    rpc.update(title, artist, album_name=album_name, status_display=status_display)
    return fake.calls[-1][1]["args"]["activity"]


def test_status_display_modes_select_expected_discord_field():
    application = _activity_for("application")
    artist = _activity_for("artist")
    album = _activity_for("album")
    track = _activity_for("track")

    assert application["status_display_type"] == 0
    assert application["state"] == "by Artist"
    assert artist["status_display_type"] == 1
    assert artist["state"] == "Artist"
    assert album["status_display_type"] == 1
    assert album["state"] == "Album"
    assert album["details"] == "Song by Artist"
    assert track["status_display_type"] == 2
    assert track["details"] == "Song"


def test_status_fields_are_valid_and_album_falls_back_to_artist():
    activity = _activity_for("album", title="A", artist="B" * 200, album_name="")
    assert activity["details"].startswith("Track: A by ")
    assert 2 <= len(activity["details"]) <= 128
    assert 2 <= len(activity["state"]) <= 128
    assert activity["state"] == ("B" * 128)

    invalid = _activity_for("not-a-mode")
    assert invalid["status_display_type"] == 1
    assert invalid["state"] == "Artist"


def test_unknown_artist_falls_back_to_amazon_music_status():
    for artist in ("", "Unknown", "Unknown Artist", "N/A", "None"):
        for mode in ("artist", "album", "track", "application"):
            activity = _activity_for(mode, artist=artist)
            assert activity["status_display_type"] == 0
            assert activity["state"] == "Unknown Artist"


def test_one_character_artist_does_not_leak_helper_label_into_byline():
    application = _activity_for("application", artist="A")
    album = _activity_for("album", artist="A")
    track = _activity_for("track", artist="A")

    assert application["state"] == "by A"
    assert album["details"] == "Song by A"
    assert track["state"] == "by A"


def test_shutdown_closes_transport_even_when_presence_clear_fails():
    class FailingClearPresence(FakePresence):
        def clear(self):
            self.calls.append(("clear", None))
            raise RuntimeError("update transport failed")

    fake = FailingClearPresence()
    rpc = make_rpc(fake)
    rpc.shutdown()
    assert [call[0] for call in fake.calls] == ["clear", "close"]
    assert rpc.connected is False
    assert rpc._closed is True


def test_shutdown_attempts_clear_after_update_marked_transport_disconnected():
    fake = FakePresence()
    rpc = make_rpc(fake)
    rpc.connected = False
    rpc.shutdown()
    assert [call[0] for call in fake.calls] == ["clear", "close"]


def test_shutdown_does_not_clear_an_already_closed_transport():
    fake = FakePresence()
    rpc = make_rpc(fake)
    rpc.shutdown()
    rpc.shutdown()
    assert [call[0] for call in fake.calls] == ["clear", "close"]


def test_concurrent_shutdown_calls_clear_and_close_only_once():
    entered = threading.Event()
    release = threading.Event()

    class BlockingPresence(FakePresence):
        def clear(self):
            self.calls.append(("clear", None))
            entered.set()
            assert release.wait(2)

    fake = BlockingPresence()
    rpc = make_rpc(fake)
    first = threading.Thread(target=rpc.shutdown)
    second = threading.Thread(target=rpc.shutdown)
    try:
        first.start()
        assert entered.wait(2)
        second.start()
    finally:
        release.set()
        first.join(2)
        if second.ident is not None:
            second.join(2)
    assert not first.is_alive() and not second.is_alive()
    assert [call[0] for call in fake.calls] == ["clear", "close"]


def test_activity_dedupe_keepalive_and_clear_use_monotonic_time(monkeypatch):
    clock = [0]
    monkeypatch.setattr(discord_rpc.time, "monotonic", lambda: clock[0])
    fake = FakePresence()
    rpc = make_rpc(fake)
    for at in (0, 3, 59, 60):
        clock[0] = at
        rpc.update("Song", "Artist", start_ts=1000, duration=200)
    assert [call[0] for call in fake.calls] == ["update", "update"]
    rpc.clear()
    rpc.update("Song", "Artist", start_ts=1000, duration=200)
    assert [call[0] for call in fake.calls] == ["update", "update", "clear", "update"]


def test_dedupe_sends_metadata_timing_pause_and_button_changes(monkeypatch):
    monkeypatch.setattr(discord_rpc.time, "sleep", lambda _: None)
    fake = FakePresence()
    rpc = make_rpc(fake)
    base = {"title": "Song", "artist": "Artist", "start_ts": 1000, "duration": 200}
    changes = [
        {}, {"duration": 201}, {"start_ts": 1003}, {"album_name": "Canonical"},
        {"album_art_url": "https://art.test/image"}, {"small_image": "pause", "small_text": "Paused"},
        {"buttons": [{"label": "Listen", "url": "https://deezer.test/1"}]},
        {"buttons": [{"label": "Listen", "url": "https://deezer.test/2"}]},
        {}, {},
    ]
    for delta in changes:
        rpc.update(**{**base, **delta})
    assert sum(call[0] == "update" for call in fake.calls) == len(changes) - 1


def test_reconnection_republishes_identical_activity(monkeypatch):
    fake = FakePresence()
    fake.connect = lambda: None
    rpc = make_rpc(fake)
    rpc.update("Song", "Artist")
    rpc.connected = False
    rpc.update("Song", "Artist")
    assert sum(call[0] == "update" for call in fake.calls) == 2


def test_failed_send_does_not_commit_dedupe_signature():
    class FailingPresence(FakePresence):
        def update(self, payload_override=None):
            raise RuntimeError("transport closed")

    rpc = make_rpc(FailingPresence())
    rpc.update("Song", "Artist")
    assert not rpc.connected
    assert getattr(rpc, "_last_activity_signature", None) is None
