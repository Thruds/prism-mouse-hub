# Third-party materials

Keep both WorkOS notices with redistributed copies. Prism Hub embeds the two notices in the app.

| Material | Source | Notice |
| --- | --- | --- |
| Dashboard, link, slider and target icons in `assets/*.rgba` | [Radix Icons](https://github.com/radix-ui/icons) | [MIT © 2022 WorkOS](assets/Radix-LICENSE.txt) |
| Control texture in `assets/radix-controls.zlib` | [Radix Themes 3.2.1](https://www.npmjs.com/package/@radix-ui/themes/v/3.2.1) | [MIT © 2023 WorkOS](assets/Radix-Themes-LICENSE.txt) |

The generated texture is already in the repository. To recreate it, [render_controls.py](design/render_controls.py) uses Python, Pillow and Playwright with Chromium. It downloads the versioned stylesheet from jsDelivr. Regular Rust builds use the checked-in texture.

## Binary distribution

The dependency versions are recorded in [Cargo.lock](Cargo.lock). Each dependency keeps its own license. Before distributing binaries, collect the applicable license texts and attribution notices for the actual build, including the fonts in `epaint_default_fonts` and the native code in `hidapi`. Keep them alongside the application and the two notices above. Inspect the target-specific dependency tree with `cargo tree --locked --target x86_64-pc-windows-msvc`.

## Technical references

- [Logitech HID++ documentation](https://github.com/Logitech/cpg-docs)
- [Windows Core Audio](https://learn.microsoft.com/windows/win32/coreaudio/endpointvolume-api)
- [ckb-next](https://github.com/ckb-next/ckb-next) and [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub)
- [ASTRO EQ communication reference](https://github.com/clorch90/astro-a50-linux)

Device names identify compatible hardware. Their trademarks belong to their respective owners.
