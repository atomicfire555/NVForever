"""Fail if a Windows build is missing dependencies or carries a corrupt ZIP."""
import hashlib
import zipfile
from pathlib import Path
from struct import unpack_from

root = Path('dist')
prefix = 'NVForever-Vegas-UNOFFICIAL/'
sums = (root / 'SHA256SUMS.txt').read_text().splitlines()
assert len(sums) == 3
for line in sums:
    value, name = line.split(maxsplit=1)
    archive = root / name.lstrip('*')
    with archive.open('rb') as data:
        assert hashlib.file_digest(data, 'sha256').hexdigest() == value, archive
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None, archive
        if 'Windows-x64' in name:
            for exe in ('nvforever', 'fnvtool', 'nvforever-launcher', 'nvf-viewer'):
                with z.open(prefix + exe + '.exe') as f:
                    data = f.read(8192)
                assert data[:2] == b'MZ'
                pe = unpack_from('<I', data, 60)[0]
                assert data[pe:pe+6] == b'PE\0\0\x64\x86', exe
            for file in ('THIRD-PARTY-LICENSES.txt', 'SOURCE.txt', 'LICENSE', 'LEGAL.md', 'LICENSE-VegasShaders.md', 'Compare.cmd', 'Measure.cmd', 'TESTING.md'):
                assert z.getinfo(prefix+file).file_size > 0, file
            for subdir in ('schemas/', 'lang/'):
                assert any(i.filename.startswith(prefix+subdir) and i.file_size for i in z.infolist())
        elif 'Source' in name:
            assert 'engine/nvf-assets/src/vegas_materials.rs' in z.namelist()
        else:
            for file in ('main.luau', 'shaders.luau', 'config.toml', 'codemod.toml'):
                assert z.getinfo('NVForever/CodeMods/vegas-shaders-nvf/' + file).file_size > 0
print('Verified three ZIPs, the four x64 executables, game resources and notices.')
