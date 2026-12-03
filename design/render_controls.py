"""Render the Radix Themes 3.2.1 controls used by the native renderer.
Requires playwright, Pillow, and the Playwright chromium browser.
Pass a Chromium executable with CHROME_BIN to use an existing installation.
"""
import io
import zlib
import os
from pathlib import Path
from urllib.request import urlopen

from PIL import Image
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
css = urlopen("https://cdn.jsdelivr.net/npm/@radix-ui/themes@3.2.1/styles.css").read().decode()
button = '<button class="rt-reset rt-BaseButton rt-Button rt-r-size-2 rt-variant-classic" style="--accent-9:{}"></button>'
slider = '<div class="rt-SliderRoot rt-r-size-2 rt-variant-classic" data-orientation="horizontal">{}</div>'
track = '<span class="rt-SliderTrack" data-orientation="horizontal">{}</span>'
thumb = '<span class="rt-SliderThumb"></span>'
switch = '<button class="rt-reset rt-SwitchRoot rt-r-size-3 rt-variant-classic" data-state="{0}"><span class="rt-SwitchThumb" data-state="{0}"></span></button>'
parts = [button.format(c) for c in ("#fbfeff", "#e4f2fc", "#ed685e")]
parts += [slider.format(track.format("")), slider.format(track.format('<span class="rt-SliderRange" style="inset:0"></span>')), slider.format(thumb)]
parts += [switch.format(state) for state in ("checked", "unchecked")]
custom = """
html,body,.radix-themes {margin:0;background:transparent!important}
.tile {width:64px;height:64px;display:grid;place-items:center}
.rt-BaseButton {width:40px;height:36px;border-radius:10px;filter:drop-shadow(0 2px 2px #283f612e)}
.rt-SliderRoot {width:40px!important;justify-content:center;--slider-track-size:8px!important;--slider-thumb-size:18px!important}
.rt-SliderTrack {height:8px!important;border-radius:99px}
.rt-SliderThumb {position:relative;--radius-thumb:99px;filter:drop-shadow(0 2px 2px #25416035)}
.rt-SliderRange {--accent-track:#3989fa}
.rt-SwitchRoot {--switch-height:24px!important;--switch-border-radius:99px!important;filter:drop-shadow(0 2px 2px #35547024)}
"""
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.environ.get("CHROME_BIN"))
    page = browser.new_page(viewport={"width":64,"height":64*len(parts)},device_scale_factor=2)
    page.set_content('<style>'+css+custom+'</style><main class="radix-themes light" data-is-root-theme="true" data-accent-color="blue" data-gray-color="slate" data-radius="large" data-scaling="100%">'+''.join('<div class="tile">'+part+'</div>' for part in parts)+'</main>')
    image = Image.open(io.BytesIO(page.screenshot(omit_background=True))).convert("RGBA")
    (root/"assets/radix-controls.zlib").write_bytes(zlib.compress(image.tobytes(), 9))
    browser.close()
