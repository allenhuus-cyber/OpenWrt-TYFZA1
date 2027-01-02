#!/usr/bin/env python3
"""Check read-only CTC port state and retained local control in a network namespace."""
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
package = root / "port/packages/tyfza1-pon-control"


def link(name):
    return json.loads(subprocess.check_output(["ip", "-j", "link", "show", name]))[0]


with tempfile.TemporaryDirectory(prefix="epon-native-", dir=root / "artifacts") as directory:
    directory = Path(directory)
    cargo = os.environ.get("TYFZA1_CARGO") or shutil.which("cargo") or "cargo"
    env = dict(os.environ, TYFZA1_FIRMWARE_VERSION=(root / "VERSION").read_text().strip())
    subprocess.run([cargo, "build", "--locked", "--manifest-path", str(package / "Cargo.toml"),
                    "-p", "tyfza1-oam", "--example", "oam_native",
                    "--target-dir", str(directory / "target")], check=True, env=env)
    binary = directory / "target/debug/examples" / ("oam_native.exe" if os.name == "nt" else "oam_native")
    device = directory / "mpcp"

    def native(branch, leaf, port, value=None):
        command = [str(binary), str(device), str(branch), str(leaf), str(port)]
        if value is not None:
            command.append(value.hex())
        result = subprocess.run(command, check=True, capture_output=True, text=True)
        lines = result.stdout.split()
        ret = int(lines[0])
        output = bytes.fromhex(lines[1]) if len(lines) > 1 else b""
        return ret, output

    for port in (0, 3):
        subprocess.run(["ip", "link", "add", f"lan{port + 1}", "type", "veth", "peer", "name", f"peer{port}"], check=True)
        subprocess.run(["ip", "link", "set", f"lan{port + 1}", "up"], check=True)
        subprocess.run(["ip", "link", "set", f"peer{port}", "up"], check=True)
    for selector, interface in ((1, "lan1"), (4, "lan4")):
        ret, output = native(7, 0x25, selector)
        assert ret == 4 and output[:4] == struct.pack("!I", 2)
        assert native(9, 5, selector, struct.pack("!I", 1))[0] == 0x87
        assert "UP" in link(interface)["flags"]
        subprocess.run(["ip", "link", "set", interface, "down"], check=True)
        assert "UP" not in link(interface)["flags"]
        ret, output = native(7, 0x25, selector)
        assert ret == 4 and output[:4] == struct.pack("!I", 1)
        assert native(9, 5, selector, struct.pack("!I", 2))[0] == 0x87
        assert "UP" not in link(interface)["flags"]
        subprocess.run(["ip", "link", "set", interface, "up"], check=True)
        assert "UP" in link(interface)["flags"]
    # Remote autonegotiation and Pause writes are not part of this OpenWrt scope.
    assert native(9, 0xc, 1, struct.pack("!I", 2))[0] == 0x87
    assert native(9, 0xb, 1, b"")[0] == 0x87
    assert native(0xc7, 0x12, 1, b"\x01")[0] == 0x87
    assert native(9, 5, 5, struct.pack("!I", 1))[0] == 0x87
    assert "UP" in link("lan1")["flags"] and "UP" in link("lan4")["flags"]
    (directory / "transceiver").write_text(
        "temperature_raw=-256 voltage_raw=33000 bias_raw=1234 tx_power_raw=5678 rx_power_raw=65535 control=00/00/00/00\n")
    ret, output = native(0xc7, 5, 1)
    assert ret == 10
    assert output[:10] == struct.pack("!5H", 0xff00, 33000, 1234, 5678, 65535)
    (directory / "transceiver").unlink()
    assert native(0xc7, 5, 1)[0] < 0
print("Native CTC: port1/4 reads target lan1/lan4; OLT writes are refused; local link control and optical raw readings remain functional")
