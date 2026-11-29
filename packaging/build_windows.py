"""Stages a standalone Windows x64 bundle, NSIS installer, portable ZIP, and checksums."""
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


def require_x64(path):
    with path.open("rb") as binary:
        header = binary.read(64)
        if len(header) == 64 and header[:2] == b"MZ":
            binary.seek(struct.unpack_from("<I", header, 60)[0])
            if binary.read(6) == b"PE\0\0\x64\x86":
                return
    raise ValueError(f"Expected a Windows x64 executable: {path.name}")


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
            require_x64(args.binaries / name)
            shutil.copyfile(args.binaries / name, stage / name)
        for folder in ("tools", "knowledge", "templates"):
            shutil.copytree(ROOT / folder, stage / folder, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        (stage / "config").mkdir()
        for template in (ROOT / "config").glob("*.example.*"):
            shutil.copyfile(template, stage / "config" / template.name)
        copy_licenses(args.metadata, stage / "licenses")
        shutil.copyfile(ROOT / "packaging/START-HERE.txt", stage / "START-HERE.txt")
        shutil.copyfile(ROOT / "src/desktop_assets/drz.ico", stage / "DRZCollective.ico")
        install_runtime(args.python_package or Path(temp) / "python.nupkg", stage / "runtime")
        require_x64(stage / "runtime/python.exe")
        subprocess.run(
            [args.makensis, f"-DOUTPUT={setup}", f"-DSTAGE={stage}", f"-DVERSION={version}", str(ROOT / "packaging/windows.nsi")],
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
    parser.add_argument("--makensis", default="makensis")
    build(parser.parse_args())
