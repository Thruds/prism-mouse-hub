# Prism Hub

Windows で Logicool PRO X 2、ASTRO A50 X、CORSAIR K70 MAX を操作する Rust 製デスクトップアプリ。対応する LIGHTSPEED レシーバー（046D:C54D、ペアリング先 1）を HID++ で読み取ります。

## 使い方

実行ファイルを開き、X / Y の DPI とリフトオフディスタンス、またはレポートレートを選んで「マウスに適用」を押します。対応値は実機から取得し、書き込み後に再取得して照合します。再読み込みすると編集中の値は実機の値に戻ります。スリープ中はマウスを動かして再読み込みしてください。G HUB のプロファイル切り替えでも実機の設定は変わることがあります。

電池は読み込み時の残量です。入力テストは枠内に届いたポインター入力を表示します。プレビューの counts は DPI からの計算値です。

## ビルド

Windows x64、MSVC Build Tools、Rust 1.95。日本語表示には Windows の游ゴシックを利用します。

    cargo +1.95.0 build --release --locked
    cargo +1.95.0 test --release --locked

生成物は target/release/prism-mouse.exe です。次の実機テストはDPI と無線レポートレートを別の対応値に変更し、読み戻してから開始時の値に戻します。

    cargo +1.95.0 test --release hardware_roundtrip -- --ignored --nocapture

[参考にした投稿](https://x.com/Y0qZb/status/2122651814881612225) ・ [HID++](https://github.com/Logitech/cpg-docs) ・ [Solaar の拡張 DPI・レポートレート設定](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/settings_templates.py)

水平・垂直を同時に変える場合は「X・Y を連動」をオンにします。数値をクリックして直接入力することもできます。

UI のアイコンは [Radix Icons](https://www.radix-ui.com/icons)（MIT）を使用。ライセンスは assets/Radix-LICENSE.txt に同梱しています。

ボタン、スライダー、スイッチは Radix Themes 3.2.1 の Classic 部品を透過画像として同梱し、Rust 側で操作状態と値に合わせて描画します。実行時のダウンロードは不要です。素材の生成コードは design/render_controls.py、利用条件は assets/Radix-Themes-LICENSE.txt にあります。


## A50 X と K70 MAX

左側の機器名から切り替えます。A50 X は Windows で有効な Game、Mic、Stream Out などの端子ごとに音量とミュートを設定できます。これは Windows の端子音量です。K70 MAX は USB 接続でバックライト輝度とポーリングレートを変更できます。レートを適用すると USB が短時間再接続されます。Prism Hub は再接続後に値を照合します。

起動引数 --a50x または --k70max で各画面を直接開けます。設定取得に失敗した場合は、接続を確認して「再読み込み」を押してください。

[Windows Core Audio](https://learn.microsoft.com/windows/win32/coreaudio/endpointvolume-api) ・ [Corsair USB プロパティの参照元](https://github.com/ckb-next/ckb-next/blob/master/src/daemon/bragi_proto.h)
