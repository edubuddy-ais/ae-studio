"""Stages a standalone Windows x64 bundle, Inno Setup installer, portable ZIP, and checksums."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import shutil
import struct
import subprocess
import tempfile
import tomllib
import urllib.request
from zipfile import ZipFile

PYTHON_VERSION = "3.13.17"
PYTHON_DIGEST = "dce409744b088f94c6e37ba41f8100c384c27e029e843237364c602d30d475e5"
PYTHON_URL = f"https://api.nuget.org/v3-flatcontainer/python/{PYTHON_VERSION}/python.{PYTHON_VERSION}.nupkg"
ROOT = Path(__file__).resolve().parents[1]
BINARIES = ("AeStudio.exe", "ae-studio.exe", "nexus-backend.exe")


def require_x64(path, graphical=False):
    with path.open("rb") as binary:
        header = binary.read(64)
        if len(header) == 64 and header[:2] == b"MZ":
            binary.seek(struct.unpack_from("<I", header, 60)[0])
            if binary.read(6) == b"PE\0\0\x64\x86":
                if graphical:
                    binary.seek(86, 1)  # PE32+ subsystem field
                    if binary.read(2) != b"\x02\x00":
                        raise ValueError(f"Expected a graphical executable: {path.name}")
                return
    raise ValueError(f"Expected a Windows x64 executable: {path.name}")


def stage_branding(icon, directory):
    data = icon.read_bytes()
    if struct.unpack_from("<HHH", data) != (0, 1, 6):
        raise ValueError("DRZ icon must contain six sizes")
    sizes = set()
    for width, height, _, _, _, depth, length, offset in struct.iter_unpack("<BBBBHHII", data[6:102]):
        size = width or 256
        png = data[offset:offset + length]
        if (height or 256) != size or depth != 32 or png[:16] != b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR":
            raise ValueError("DRZ icon entries must be square 32-bit PNGs")
        if struct.unpack_from(">IIBB", png, 16) != (size, size, 8, 6):
            raise ValueError("DRZ icon entries must have matching dimensions and alpha")
        sizes.add(size)
        if size in (48, 128):
            (directory / f"wizard-logo-{size}.png").write_bytes(png)
    if sizes != {16, 32, 48, 64, 128, 256}:
        raise ValueError("DRZ icon is missing a required resolution")


def install_runtime(source, target):
    if not source.is_file():
        request = urllib.request.Request(PYTHON_URL, headers={"User-Agent": "Ae-Studio-Packaging"})
        with urllib.request.urlopen(request, timeout=60) as response, source.open("xb") as out:
            shutil.copyfileobj(response, out)
    with source.open("rb") as downloaded:
        if hashlib.file_digest(downloaded, "sha256").hexdigest() != PYTHON_DIGEST:
            raise ValueError("Python package checksum mismatch")
    with ZipFile(source) as archive:
        for item in archive.infolist():
            path = PurePosixPath(item.filename)
            if not path.parts or path.parts[0] != "tools" or len(path.parts) < 2:
                continue
            relative = path.parts[1:]
            if item.is_dir() or ".." in relative or any("\\" in part for part in relative):
                continue
            if relative[0] not in ("DLLs", "Lib") and not relative[0].endswith((".dll", ".exe", ".txt")):
                continue
            if relative[:2] in (("Lib", "test"), ("Lib", "idlelib"), ("Lib", "tkinter"), ("Lib", "turtledemo"), ("Lib", "ensurepip"), ("Lib", "venv")):
                continue
            output = target.joinpath(*relative)
            output.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(item) as part, output.open("wb") as out:
                shutil.copyfileobj(part, out)
    for required in ("python.exe", "python313.dll", "DLLs/_ssl.pyd", "LICENSE.txt"):
        if not (target / required).is_file():
            raise ValueError(f"Bundled Python file is missing: {required}")


def copy_licenses(metadata, target):
    target.mkdir()
    shutil.copyfile(
        ROOT / "src/desktop_assets/PlusJakartaSans-OFL.txt",
        target / "PlusJakartaSans-OFL.txt",
    )
    cargo = json.loads(metadata.read_text(encoding="utf-8-sig"))
    notices = []
    for package in cargo["packages"]:
        directory = Path(package["manifest_path"]).parent
        name = f"{package['name']}-{package['version']}"
        notices.append(f"{name} — {package['license'] or 'See package notices'}")
        for file in directory.iterdir():
            if file.is_file() and file.name.upper().startswith(("LICENSE", "NOTICE", "COPYING")):
                shutil.copyfile(file, target / f"{name}-{file.name}")
    (target / "Rust-dependencies.txt").write_text("\n".join(sorted(notices)) + "\n", encoding="utf-8")


def build(args):
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    setup = output / "DRZCollective-Setup.exe"
    portable = output / f"DRZCollective-{version}-portable-x64.zip"
    with tempfile.TemporaryDirectory(prefix="ae-package-") as temp:
        stage = Path(temp) / "DRZ Collective"
        stage.mkdir()
        for name in BINARIES:
            require_x64(args.binaries / name, graphical=name != "nexus-backend.exe")
            shutil.copyfile(args.binaries / name, stage / name)
        for folder in ("tools", "knowledge", "templates"):
            shutil.copytree(ROOT / folder, stage / folder, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        (stage / "config").mkdir()
        for template in (ROOT / "config").glob("*.example.*"):
            shutil.copyfile(template, stage / "config" / template.name)
        copy_licenses(args.metadata, stage / "licenses")
        shutil.copyfile(ROOT / "packaging/START-HERE.txt", stage / "START-HERE.txt")
        shutil.copyfile(ROOT / "src/desktop_assets/drz.ico", stage / "DRZCollective.ico")
        stage_branding(stage / "DRZCollective.ico", Path(temp))
        install_runtime(args.python_package or Path(temp) / "python.nupkg", stage / "runtime")
        require_x64(stage / "runtime/python.exe")
        subprocess.run(
            [
                args.iscc, "/Qp", f"/DOutput={output}", f"/DStage={stage}",
                f"/DVersion={version}", f"/DBranding={temp}", f"/DAssets={ROOT / 'src/desktop_assets'}",
                str(ROOT / "packaging/windows.iss"),
            ],
            check=True, cwd=ROOT,
        )
        shutil.make_archive(str(portable.with_suffix("")), "zip", root_dir=stage.parent, base_dir=stage.name)
    with (output / "SHA256SUMS.txt").open("w", encoding="ascii") as sums:
        for path in (setup, portable):
            with path.open("rb") as f:
                sums.write(f"{hashlib.file_digest(f, 'sha256').hexdigest()}  {path.name}\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binaries", type=Path, required=True)
    parser.add_argument("--metadata", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--python-package", type=Path)
    parser.add_argument("--iscc", default="ISCC.exe")
    build(parser.parse_args())
