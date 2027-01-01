#!/usr/bin/env python3
"""Exercise the freestanding ZDS client against a strict local protocol fixture."""

import os
import socket
import struct
import subprocess
import sys

SOCKET_PATH = "/tmp/zikriyon-zds.sock"
HEADER_SIZE = 20
MAX_PIXEL_CHUNK = 228
SURFACE_HANDLES = [0x80001234, 0x80001235, 0x80001236, 0x80001237]
PIXEL_BYTES = 64 * 40 * 4
CENTER_WIDTH = 192
CENTER_HEIGHT = 60
CENTER_PIXEL_BYTES = CENTER_WIDTH * CENTER_HEIGHT * 4


def recv_exact(connection: socket.socket, count: int) -> bytes:
    data = bytearray()
    while len(data) < count:
        chunk = connection.recv(count - len(data))
        if not chunk:
            raise AssertionError("ZDS probe closed the stream before a complete frame")
        data.extend(chunk)
    return bytes(data)


def recv_request(connection: socket.socket, expected_id: int):
    header = recv_exact(connection, HEADER_SIZE)
    magic, version, opcode, length, request_id, flags = struct.unpack("<4sHHIII", header)
    assert magic == b"ZDS1", "bad request magic"
    assert version == 1, "unsupported request version"
    assert HEADER_SIZE <= length <= 256, "request length outside protocol bounds"
    assert request_id == expected_id, f"request ID {request_id}, expected {expected_id}"
    assert flags == 0, "reserved request flags must be zero"
    return opcode, recv_exact(connection, length - HEADER_SIZE)


def send_response(connection: socket.socket, request_id: int, extra: bytes = b"") -> None:
    payload = struct.pack("<H", 0) + extra
    length = HEADER_SIZE + len(payload)
    header = struct.pack("<4sHHIII", b"ZDS1", 1, 0x8000, length, request_id, 0)
    connection.sendall(header + payload)


def main() -> int:
    if len(sys.argv) != 2:
        raise SystemExit("usage: zds_probe_mock_server.py PATH_TO_ZDS_PROBE")
    binary = os.path.abspath(sys.argv[1])
    try:
        os.unlink(SOCKET_PATH)
    except FileNotFoundError:
        pass

    listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    process = None
    uploaded = 0
    chunks = 0
    try:
        listener.bind(SOCKET_PATH)
        listener.listen(1)
        listener.settimeout(10)
        process = subprocess.Popen([binary], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        connection, _ = listener.accept()
        with connection:
            connection.settimeout(10)

            opcode, payload = recv_request(connection, 1)
            assert opcode == 1 and payload == b"", "expected empty HELLO"
            send_response(connection, 1)

            request_id = 2
            handles = []
            for surface_index in range(4):
                opcode, payload = recv_request(connection, request_id)
                assert opcode == 2 and len(payload) == 20, "expected SURFACE_CREATE"
                x, y, width, height, pixel_format, flags, reserved_a, reserved_b = struct.unpack("<IIII4B", payload)
                expected_geometry = (480, 360, CENTER_WIDTH, CENTER_HEIGHT) if surface_index == 3 else (
                    40 + surface_index * 20, 40 + surface_index * 10, 64, 40
                )
                assert (x, y, width, height) == expected_geometry
                assert pixel_format == 0 and flags == 1 and reserved_a == reserved_b == 0
                handle = SURFACE_HANDLES[surface_index]
                handles.append(handle)
                send_response(connection, request_id, struct.pack("<I", handle))
                request_id += 1

                surface_pixel_bytes = CENTER_PIXEL_BYTES if surface_index == 3 else PIXEL_BYTES
                expected_offset = 0
                while expected_offset < surface_pixel_bytes:
                    opcode, payload = recv_request(connection, request_id)
                    assert opcode == 7 and len(payload) >= 9, "expected SURFACE_PIXELS"
                    received_handle, offset = struct.unpack("<II", payload[:8])
                    pixels = payload[8:]
                    assert received_handle == handle
                    assert offset == expected_offset, "pixel chunks must be contiguous"
                    assert 0 < len(pixels) <= MAX_PIXEL_CHUNK
                    assert len(pixels) % 4 == 0
                    expected = bytearray()
                    for index in range(0, len(pixels), 4):
                        pixel_index = (offset + index) // 4
                        expected.extend((190 + pixel_index % 40, 120 + pixel_index % 60, 35 + surface_index * 40, 255))
                    assert pixels == expected, "BGRA32 pixel payload differs from expected pattern"
                    expected_offset += len(pixels)
                    uploaded += len(pixels)
                    chunks += 1
                    send_response(connection, request_id)
                    request_id += 1

            opcode, payload = recv_request(connection, request_id)
            assert opcode == 5 and payload == struct.pack("<I", handles[-1]), "expected FOCUS_REQUEST"
            send_response(connection, request_id)
            request_id += 1

            opcode, payload = recv_request(connection, request_id)
            assert opcode == 6 and payload == struct.pack("<H", 8), "expected bounded EVENT_READ"
            event = struct.pack("<BBHiiiII", 7, 0, 30, 1, 0, 0, 0x12345678, handles[-1])  # KEY press
            send_response(connection, request_id, struct.pack("<H", 1) + event)
            request_id += 1

            opcode, payload = recv_request(connection, request_id)
            assert opcode == 6 and payload == struct.pack("<H", 8), "expected second bounded EVENT_READ"
            pointer_event = struct.pack("<BBHiiiII", 9, 0, 272, 1, 512, 384, 0x12345679, handles[-1])
            send_response(connection, request_id, struct.pack("<H", 1) + pointer_event)
            request_id += 1

            for handle in handles:
                opcode, payload = recv_request(connection, request_id)
                assert opcode == 4 and payload == struct.pack("<I", handle), "expected SURFACE_DESTROY"
                send_response(connection, request_id)
                request_id += 1

        stdout, stderr = process.communicate(timeout=10)
        assert process.returncode == 0, f"probe exit={process.returncode}; stdout={stdout!r}; stderr={stderr!r}"
        assert "four surfaces, pixels, z-order, focus, keyboard/pointer events and destroy passed" in stdout
        expected_uploaded = PIXEL_BYTES * 3 + CENTER_PIXEL_BYTES
        expected_chunks = 3 * ((PIXEL_BYTES + MAX_PIXEL_CHUNK - 1) // MAX_PIXEL_CHUNK) + (
            (CENTER_PIXEL_BYTES + MAX_PIXEL_CHUNK - 1) // MAX_PIXEL_CHUNK
        )
        assert uploaded == expected_uploaded
        assert chunks == expected_chunks
        print(f"ZDS static client lifecycle passed: 4 surfaces, {chunks} pixel frames, {uploaded} BGRA32 bytes")
        return 0
    finally:
        if process is not None and process.poll() is None:
            process.kill()
            process.wait()
        listener.close()
        try:
            os.unlink(SOCKET_PATH)
        except FileNotFoundError:
            pass


if __name__ == "__main__":
    raise SystemExit(main())
