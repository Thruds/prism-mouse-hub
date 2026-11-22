# Prism Hub

WindowsでPRO X SUPERLIGHT 2、ASTRO A50 X、CORSAIR K70 MAXを設定するデスクトップアプリです。G HUBとiCUEの起動は不要です。

## 接続と設定

- **PRO X SUPERLIGHT 2** はUSB有線（046D:C09B）とLIGHTSPEEDレシーバー（046D:C54D、ペアリング先1）に対応します。マウス画面で接続の変化を検出します。水平・垂直DPI、感度の連動、リフトオフディスタンス、ポーリングレート、LIGHTFORCE、ゲーミングサーフェスを設定できます。入力テストでは枠内の軌跡とクリック回数を確認できます。
- **ASTRO A50 X** はUSB接続のベースステーションと通信します。本体音量、サイドトーン、ベースの表示輝度を設定し、電池残量とGame / Voiceバランスを確認できます。「再生EQ」と「マイクEQ」では、各10バンドの中心周波数、帯域幅（Q）、ゲインを個別に調整できます。本体から現在値を読み込み、「EQを本体に適用」で編集した値を書き戻します。「Windows 音量」では有効なA50 X端子ごとに音量とミュートを変更できます。
- **K70 MAX** はUSB接続でバックライト輝度、ポーリングレート、ラピッドトリガーのオン・オフ、Win Lockと対象ショートカットを設定できます。キー別設定では第1・第2作動点と各リセット点を編集できます。レート変更時にはキーボードが短時間再接続されます。

設定の下に操作の効果を表示します。「適用」がある項目はボタンで書き込みます。マウスのモードとキーボードのスイッチは選択時に反映されます。デバイスの応答を読み戻して変更を確認します。左側の機器名で切り替えるか、起動引数 `--a50x` / `--k70max` で直接開けます。

## ボタン・マクロ・キー別RGB

- マウスの「ボタン割り当て」で保存先を選び、5個のボタンの操作をまとめて編集します。「マウスに保存」は該当プロファイルを更新します。「このプロファイルを使う」は本体をオンボードモードにして、そのプロファイルのDPIなども呼び出します。元のホストモードへもこの画面から戻せます。
- K70 MAXの「マクロ・キー別RGB」から「マクロ」を開きます。開始キーと操作列を保存して有効にすると、Prism Hub起動中にK70 MAXの入力を識別して実行します。例は `Ctrl+C, 150ms, Ctrl+V` です。開始キー本来の入力も対象アプリに届きます。
- 「キー別RGB」で日本語配列のキーを選び、色を編集します。「キーボードに適用」を押したときに配色全体を直接USBで送ります。「本体の照明に戻す」はオンボード照明に切り替えます。編集中の色を起動時に自動送信することはありません。
- 保存済みのマクロと最後に適用した配色は、Windowsユーザーごとの `%LOCALAPPDATA%/Prism Hub` に保存します。

## 本体マクロと通知領域

K70 MAXの「マクロ」で開始キーと操作列を指定し、「キーボード本体に保存」を押すと、使用中の本体プロファイルの記録済みマクロを更新します。初めて割り当てるキーは、画面内の「新しい開始キーを本体に登録する」に従ってキーボードで一度記録してください。本体マクロはPrism Hubが完全終了していても動作し、開始キーの入力を置き換えます。「このPCに保存」は従来のWindows側のマクロ用です。

最小化または閉じるボタンでPrism Hubを通知領域に格納します。青いPのアイコンをクリックすると画面に戻ります。終了するときはアイコンを右クリックし「完全に終了」を選びます。

## ビルド

Windows x64、MSVC Build Tools、Rust 1.95でビルドします。日本語フォントにはWindowsの游ゴシックを使用します。

    cargo +1.95.0 build --release --locked
    cargo +1.95.0 test --release --locked

生成物は `target/release/prism-mouse.exe` です。ignoredのテストには対応する実機が必要です。各テストは実機の設定値を変更して読み戻し、元の値に戻します。

## 参照・ライセンス

アイコンはRadix Icons、ボタン・スライダー・スイッチはRadix Themes 3.2.1を使用しています。透過素材とライセンスはassets、生成コードはdesign/render_controls.pyにあります。

[Radix Themes](https://www.radix-ui.com/themes) ・ [HID++](https://github.com/Logitech/cpg-docs) ・ [Windows Core Audio](https://learn.microsoft.com/windows/win32/coreaudio/endpointvolume-api) ・ [ckb-next](https://github.com/ckb-next/ckb-next) ・ [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub) ・ [ASTRO EQ通信の参考資料](https://github.com/clorch90/astro-a50-linux)
