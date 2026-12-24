"""Check the release tag or package the native release build on its runner."""

import argparse
import json
from pathlib import Path
import plistlib
import shutil
import subprocess
import tarfile
import tempfile


def rust_build():
    metadata = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
        text=True,
    )
    project = json.loads(metadata)
    version = next(pkg["version"] for pkg in project["packages"] if pkg["name"] == "boni")
    return version, Path(project["target_directory"]) / "release"


def mac_bundle(staging, binary, version):
    app = staging / "Boni.app"
    contents = app / "Contents"
    for directory in ("MacOS", "Resources"):
        (contents / directory).mkdir(parents=True)
    shutil.copy2(binary, contents / "MacOS/boni")
    shutil.copy2("assets/boni.icns", contents / "Resources/boni.icns")
    with (contents / "Info.plist").open("wb") as file:
        plistlib.dump(
            {
                "CFBundleDevelopmentRegion": "en",
                "CFBundleDisplayName": "Boni",
                "CFBundleExecutable": "boni",
                "CFBundleIconFile": "boni.icns",
                "CFBundleIdentifier": "io.github.szega83.boni",
                "CFBundleInfoDictionaryVersion": "6.0",
                "CFBundleName": "Boni",
                "CFBundlePackageType": "APPL",
                "CFBundleShortVersionString": version,
                "CFBundleVersion": version.split("-", 1)[0].split("+", 1)[0],
                "NSHighResolutionCapable": True,
            },
            file,
        )
    subprocess.run(["codesign", "--force", "--sign", "-", app], check=True)
    subprocess.run(["codesign", "--verify", "--strict", app], check=True)


def package(platform):
    version, output = rust_build()
    binary = output / ("boni.exe" if platform == "windows-x64" else "boni")
    dist = Path("dist").resolve()
    dist.mkdir(exist_ok=True)
    archive = dist / f"Boni-{platform}"
    with tempfile.TemporaryDirectory() as temp:
        staging = Path(temp)
        for notice in ("LICENSE", "THIRD-PARTY-NOTICES.html", "FONT-NOTICES.txt"):
            shutil.copy2(notice, staging)
        sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        rust_notices = Path(sysroot) / "share/doc/rust"
        shutil.copy2(rust_notices / "COPYRIGHT-library.html", staging / "RUST-NOTICES.html")
        shutil.copytree(rust_notices / "licenses", staging / "rust-licenses")
        if platform == "linux-x64":
            shutil.copy2(binary, staging / "boni")
            shutil.copy2("assets/install-linux.sh", staging)
            shutil.copy2("assets/boni.desktop", staging)
            shutil.copytree("assets/icons", staging / "icons")
            with tarfile.open(f"{archive}.tar.gz", "w:gz") as tar:
                tar.add(staging, arcname="Boni-linux-x64")
        elif platform == "windows-x64":
            shutil.copy2(binary, staging / "Boni.exe")
            shutil.make_archive(str(archive), "zip", staging)
        else:
            mac_bundle(staging, binary, version)
            subprocess.run(
                ["ditto", "-c", "-k", "--sequesterRsrc", staging, f"{archive}.zip"],
                check=True,
            )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "action",
        choices=["check-tag", "linux-x64", "windows-x64", "macos-arm64", "macos-x64"],
    )
    parser.add_argument("tag", nargs="?")
    args = parser.parse_args()
    if args.action == "check-tag":
        version, _ = rust_build()
        expected = f"v{version}"
        if args.tag != expected:
            parser.error(f"release tag {args.tag!r} must match {expected!r}")
    else:
        package(args.action)


if __name__ == "__main__":
    main()
