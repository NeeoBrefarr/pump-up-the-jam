"""只从已校验的 v1.0.0 发行包提取视频，程序必须来自本次编译。"""
import argparse
import hashlib
import plistlib
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / 'dist'
NAME = 'Pump Up the Jam'
EXE = 'cunk-jam-daemon'
DIGEST = '4fa154bcfbf83dd3f2d5aaacc32df5ea81c4a5ffcfae7c5a28d9731c18f02dd7'
MOVIES = ('movies/origin.mp4', 'movies/germany.mp4')


def run(*args):
    subprocess.run(args, check=True)


def mac_app(folder, arch, version):
    app = folder / (NAME + '.app')
    contents = app / 'Contents'
    binary = contents / 'MacOS' / EXE
    binary.parent.mkdir(parents=True)
    arm = ROOT / 'target/aarch64-apple-darwin/release' / EXE
    intel = ROOT / 'target/x86_64-apple-darwin/release' / EXE
    if arch == 'Universal':
        run('lipo', '-create', arm, intel, '-output', binary)
        run('lipo', binary, '-verify_arch', 'arm64', 'x86_64')
    else:
        shutil.copy2(arm if arch == 'arm64' else intel, binary)
        run('lipo', binary, '-verify_arch', 'arm64' if arch == 'arm64' else 'x86_64')
    binary.chmod(0o755)
    info = dict(CFBundleIdentifier='io.github.neeobrefarr.pump-up-the-jam',
                CFBundleExecutable=EXE, CFBundleName=NAME, CFBundleDisplayName=NAME,
                CFBundlePackageType='APPL', CFBundleInfoDictionaryVersion='6.0',
                CFBundleVersion=version, CFBundleShortVersionString=version,
                LSMinimumSystemVersion='13.0', LSUIElement=True,
                NSHighResolutionCapable=True, NSPrincipalClass='NSApplication')
    (contents / 'Info.plist').write_bytes(plistlib.dumps(info))
    run('plutil', '-lint', contents / 'Info.plist')
    shutil.copytree(folder.parent / 'movies', contents / 'Resources/movies')
    # 临时签名只校验包完整性，不等同于 Developer ID 签名和公证。
    run('codesign', '--force', '--sign', '-', app)
    run('codesign', '--verify', '--strict', '--verbose', app)
    return app


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('platform', choices=['Windows', 'macOS'])
    parser.add_argument('archive', type=Path, nargs='?', default=DIST / 'Pump-Up-the-Jam-v1.0.0.zip')
    args = parser.parse_args()
    if hashlib.sha256(args.archive.read_bytes()).hexdigest() != DIGEST:
        raise SystemExit('视频源压缩包 SHA-256 不匹配，已取消打包')
    DIST.mkdir(exist_ok=True)
    version = next(line.split('"')[1] for line in (ROOT/'Cargo.toml').read_text(encoding='utf8').splitlines() if line.startswith('version = '))
    with tempfile.TemporaryDirectory(dir=DIST) as tmp:
        root = Path(tmp)
        with zipfile.ZipFile(args.archive) as source:
            for entry in MOVIES:
                source.extract(entry, root)
        for arch in (['x64'] if args.platform == 'Windows' else ['arm64', 'x64', 'Universal']):
            out = root / f'Pump-Up-the-Jam-v{version}-{args.platform}-{arch}.zip'
            if args.platform == 'Windows':
                with zipfile.ZipFile(out, 'x', zipfile.ZIP_DEFLATED) as archive:
                    archive.write(ROOT / 'target/release' / (EXE+'.exe'), EXE+'.exe')
                    for entry in MOVIES:
                        archive.write(root / entry, entry)
            else:
                app = mac_app(root / arch, arch, version)
                run('ditto', '-c', '-k', '--keepParent', app, out)
            with zipfile.ZipFile(out) as archive:
                if archive.testzip() is not None:
                    raise SystemExit('ZIP 完整性校验失败')
                prefix = '' if args.platform == 'Windows' else NAME+'.app/Contents/Resources/'
                for entry in MOVIES:
                    archive.getinfo(prefix+entry)
            print(out.name, hashlib.sha256(out.read_bytes()).hexdigest())
            out.replace(DIST / out.name)


if __name__ == '__main__':
    main()
