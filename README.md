# Prism Hub

WindowsでPRO X SUPERLIGHT 2、ASTRO A50 X、CORSAIR K70 MAXを設定するデスクトップアプリです。G HUBとiCUEの起動は不要です。

## 接続と設定

- **PRO X SUPERLIGHT 2** はUSB有線（046D:C09B）とLIGHTSPEEDレシーバー（046D:C54D、ペアリング先1）に対応します。マウス画面で接続の変化を検出します。水平・垂直DPI、感度の連動、リフトオフディスタンス、ポーリングレート、LIGHTFORCE、ゲーミングサーフェスを設定できます。入力テストでは枠内の軌跡とクリック回数を確認できます。
- **ASTRO A50 X** はUSB接続のベースステーションと通信します。本体音量、サイドトーン、ベースの表示輝度を設定し、電池残量とGame / Voiceバランスを確認できます。「Windows 音量」では有効なA50 X端子ごとに音量とミュートを変更できます。
- **K70 MAX** はUSB接続でバックライト輝度、ポーリングレート、ラピッドトリガーのオン・オフ、Win Lockと対象ショートカットを設定できます。キー別設定では第1・第2作動点と各リセット点を編集できます。レート変更時にはキーボードが短時間再接続されます。

設定の下に操作の効果を表示します。「適用」がある項目はボタンで書き込みます。マウスのモードとキーボードのスイッチは選択時に反映されます。デバイスの応答を読み戻して変更を確認します。左側の機器名で切り替えるか、起動引数 `--a50x` / `--k70max` で直接開けます。

## ビルド

Windows x64、MSVC Build Tools、Rust 1.95でビルドします。日本語フォントにはWindowsの游ゴシックを使用します。

    cargo +1.95.0 build --release --locked
    cargo +1.95.0 test --release --locked

生成物は `target/release/prism-mouse.exe` です。ignoredのテストには対応する実機が必要です。各テストは実機の設定値を変更して読み戻し、元の値に戻します。

## 参照・ライセンス

アイコンはRadix Icons、ボタン・スライダー・スイッチはRadix Themes 3.2.1を使用しています。透過素材とライセンスはassets、生成コードはdesign/render_controls.pyにあります。

[Radix Themes](https://www.radix-ui.com/themes) ・ [HID++](https://github.com/Logitech/cpg-docs) ・ [Windows Core Audio](https://learn.microsoft.com/windows/win32/coreaudio/endpointvolume-api) ・ [ckb-next](https://github.com/ckb-next/ckb-next) ・ [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub)
