"""Build an unsigned Microsoft Store MSIX using the reserved Partner Center identity."""
import argparse
import hashlib
from pathlib import Path
import re
import shutil
import subprocess
from xml.sax.saxutils import escape

from PIL import Image

IDENTITY = 'Telephonics.MediaManagerTVMovies'
PUBLISHER = 'CN=68AC1ED0-3A20-4DE9-BE4E-A9C4D1EC6A4A'
DISPLAY_NAME = 'Media Manager: TV & Movies'


def manifest(version):
    if not re.fullmatch(r'\d+\.\d+\.\d+\.0', version):
        raise ValueError('Store version must be major.minor.patch.0')
    if any(int(part) > 65535 for part in version.split('.')):
        raise ValueError('MSIX version component is too large')
    return f'''<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
 xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
 xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
 xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
 IgnorableNamespaces="uap uap10 rescap">
 <Identity Name="{IDENTITY}" Publisher="{PUBLISHER}" Version="{version}" ProcessorArchitecture="x64" />
 <Properties><DisplayName>{escape(DISPLAY_NAME)}</DisplayName><PublisherDisplayName>Telephonics</PublisherDisplayName><Description>Organize and rename your movie and TV library.</Description><Logo>Assets\\StoreLogo.png</Logo></Properties>
 <Resources><Resource Language="en-US" /></Resources>
 <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" /></Dependencies>
 <Applications><Application Id="MediaManager" Executable="Media-Manager.exe" uap10:RuntimeBehavior="packagedClassicApp" uap10:TrustLevel="mediumIL">
 <uap:VisualElements DisplayName="{escape(DISPLAY_NAME)}" Description="Organize and rename your movie and TV library." Square150x150Logo="Assets\\Square150x150Logo.png" Square44x44Logo="Assets\\Square44x44Logo.png" BackgroundColor="transparent" />
 </Application></Applications>
 <Capabilities><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', required=True)
    parser.add_argument('--binaries', type=Path, default=Path('target/release'))
    parser.add_argument('--out', type=Path, default=Path('dist/microsoft-store'))
    parser.add_argument('--sdk-bin', type=Path, required=True)
    args = parser.parse_args()
    xml = manifest(args.version + '.0')
    root = args.out / 'package'
    if root.exists():
        raise SystemExit('Package directory already exists; choose a new output directory.')
    root.mkdir(parents=True)
    for source, destination in [('tv-manager-app.exe', 'Media-Manager.exe'), ('tv-manager-server.exe', 'media-manager-server.exe')]:
        shutil.copy2(args.binaries / source, root / destination)
    # MSVC release builds are preferred. Also retain explicitly supplied runtime DLLs.
    for source in args.binaries.glob('*.dll'):
        shutil.copy2(source, root / source.name)
    if b'webview2loader.dll' in (root / 'Media-Manager.exe').read_bytes().lower() and not (root / 'WebView2Loader.dll').exists():
        candidates = sorted(args.binaries.glob('build/webview2-com-sys-*/out/x64/WebView2Loader.dll'))
        if not candidates:
            raise SystemExit('WebView2Loader.dll was not found')
        shutil.copy2(candidates[-1], root / 'WebView2Loader.dll')
    for name in ['LICENSE', 'THIRD_PARTY_NOTICES.md']:
        shutil.copy2(name, root / name)
    assets = root / 'Assets'
    assets.mkdir()
    with Image.open('assets/branding/app-icon.png') as image:
        image = image.convert('RGBA')
        for name, size in [('StoreLogo.png', 50), ('Square150x150Logo.png', 150), ('Square44x44Logo.png', 44)]:
            image.resize((size, size), Image.Resampling.LANCZOS).save(assets / name)
        image.resize((300, 300), Image.Resampling.LANCZOS).save(args.out / 'Pro-300.png')
        image.resize((1080, 1080), Image.Resampling.LANCZOS).save(args.out / 'Store-1080.png')
    (root / 'AppxManifest.xml').write_text(xml, encoding='utf-8')
    config = args.out / 'priconfig.xml'
    subprocess.run([str(args.sdk_bin / 'makepri.exe'), 'createconfig', '/cf', str(config.resolve()), '/dq', 'en-US', '/o'], check=True)
    subprocess.run([str(args.sdk_bin / 'makepri.exe'), 'new', '/pr', str(root.resolve()), '/cf', str(config.resolve()), '/of', str((root / 'resources.pri').resolve()), '/o'], check=True)
    package = args.out / f'Media-Manager-{args.version}-windows-x64.msix'
    subprocess.run([str(args.sdk_bin / 'makeappx.exe'), 'pack', '/d', str(root.resolve()), '/p', str(package.resolve()), '/o'], check=True)
    with package.open('rb') as stream:
        checksum = hashlib.file_digest(stream, 'sha256').hexdigest()
    package.with_suffix('.msix.sha256').write_text(f'{checksum}  {package.name}\n', encoding='utf-8')
    print(package)


if __name__ == '__main__':
    main()
