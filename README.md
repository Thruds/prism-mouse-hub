# Prism Hub

Windows で Logicool PRO X 2 を操作する Rust 製デスクトップアプリ。対応する LIGHTSPEED レシーバー（046D:C54D、ペアリング先 1）を HID++ で読み取ります。

## 使い方

実行ファイルを開き、X / Y の DPI とリフトオフディスタンス、またはレポートレートを選んで「マウスに適用」を押します。対応値は実機から取得し、書き込み後に再取得して照合します。再読み込みすると編集中の値は実機の値に戻ります。スリープ中はマウスを動かして再読み込みしてください。G HUB のプロファイル切り替えでも実機の設定は変わることがあります。

電池は読み込み時の残量です。入力テストは枠内に届いたポインター入力を表示します。プレビューの counts は DPI からの計算値です。

## ビルド

Windows x64、MSVC Build Tools、Rust 1.95。日本語表示には Windows の游ゴシックを利用します。

    cargo +1.95.0 build --release --locked
    cargo +1.95.0 test --release --locked

生成物は target/release/prism-mouse.exe です。次の実機テストは現在の設定値を書き戻します。

    cargo +1.95.0 test --release hardware_roundtrip -- --ignored --nocapture

[参考にした投稿](https://x.com/Y0qZb/status/2122651814881612225) ・ [HID++](https://github.com/Logitech/cpg-docs) ・ [Solaar の拡張 DPI・レポートレート設定](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/settings_templates.py)
