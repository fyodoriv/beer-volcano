"""Render scalable artwork to Finder and menu bar resources."""
from pathlib import Path
import base64
from subprocess import run
import struct
import sys
from tempfile import TemporaryDirectory

ART = Path(__file__).parents[1] / "art"

def render(art, width, output):
    run(['rsvg-convert', '-w', str(width), '-o', str(output)],input=art,check=True)
    assert struct.unpack('>I',output.read_bytes()[16:20])[0] == width

def build(resources):
    resources.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as tmp:
        images=Path(tmp)/'PastafarianPlay.iconset'
        images.mkdir()
        face=ART/'PastafarianPlay.png'
        for size in (16,32,128,256,512):
            for scale,suffix in [(1,''),(2,'@2x')]:
                output=images/f'icon_{size}x{size}{suffix}.png'
                run(['/usr/bin/sips','-Z',str(size*scale),str(face),'--out',str(output)],
                    capture_output=True,check=True)
                assert struct.unpack('>II',output.read_bytes()[16:24])==(size*scale,)*2
        badge=base64.b64encode((images/'icon_256x256.png').read_bytes()).decode()
        for page in ('Guide.html','panel.html'):
            dest=resources/page
            template=dest.read_text()
            assert template.count("../art/PastafarianPlay.png")==1
            dest.write_text(template.replace("../art/PastafarianPlay.png","data:image/png;base64,"+badge))
        target=resources/'PastafarianPlay.icns'
        run(['iconutil','-c','icns','-o',str(target),str(images)],check=True)
        check=Path(tmp)/'check.iconset'
        run(['iconutil','-c','iconset','-o',str(check),str(target)],check=True)
        assert {p.name for p in images.glob('*.png')} <= {p.name for p in check.glob('*.png')}
        print('PASS Finder icon round trip at ten sizes')
    for name,mark in [('Off','M10.5 9h5v5h-5Z'),('On','M11 8.1L16.7 11.5L11 14.9Z')]:
        art=(ART/'Menu.svg').read_text().replace('M10.5 9h5v5h-5Z',mark).encode()
        for scale,suffix in [(1,''),(2,'@2x')]:
            render(art,26*scale,resources/f'Switch{name}{suffix}.png')
    assert (resources/'SwitchOff.png').read_bytes() != (resources/'SwitchOn.png').read_bytes()
    print('PASS distinct template icons at both scales')

if __name__=='__main__':
    build(Path(sys.argv[1]))
