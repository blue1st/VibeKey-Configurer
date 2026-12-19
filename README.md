# VibeKey Configurer (Ulanzi AU05)

<p align="center">
  <img src="src-tauri/icons/icon.png" width="128" height="128" alt="VibeKey Configurer Icon" />
</p>

<p align="center">
  <b>Open-Source Local Configurator, Resident Driver & AI Hooks LED Controller for Ulanzi AU05 Vibe Key (macOS)</b>
</p>

<p align="center">
  <a href="https://github.com/blue1st/VibeKey-Configurer/releases"><img src="https://img.shields.io/github/v/release/blue1st/VibeKey-Configurer?style=flat-square&color=0284c7" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square" alt="License"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20(Universal)-lightgrey.svg?style=flat-square" alt="Platform">
  <img src="https://img.shields.io/badge/tauri-v2-orange.svg?style=flat-square" alt="Tauri v2">
</p>

---

## 概要

公式の **Ulanzi Studio** を使わず、**Ulanzi AU05 Vibe Key** を macOS 上で完全ローカル・超軽量に制御するためのオープンソース Tauri（Rust + React）デスクトップアプリ＆メニューバー常駐ドライバです。

USB HID ベンダーチャネル（VID `0xFFF1` / PID `0x00DD`, Usage Page `0xFFFC`, Report ID `0x55`）で TEA 暗号化通信を直接行い、公式アプリでは隠されているハードウェア設定の解放や、**Antigravity / Claude Code / Codex / 汎用シェル** からの LED 呼吸通知連携を実現します。

---

## 公式アプリ（Ulanzi Studio）との違い

| 機能・観点 | 公式 Ulanzi Studio | VibeKey Configurer |
| :--- | :--- | :--- |
| **スタンバイ時間** | 5 分固定で変更不可 | **1 分〜30 分など自由に変更可能**（スリープ時間も細かく設定可） |
| **ノイズリダクション** | ON / OFF トグルのみ | **デュアルマイク 4 閾値（`mic1/2 low/high`）**・マイク有効化・LED 点滅まで調整可 |
| **LED 制御** | 3 モード＋全体輝度のみ | **4 灯（K1〜K3 / ノブ）を個別に 消灯 / 常灯 / 呼吸 で制御** |
| **AI ステータス LED 連携** | ChatGPT / Claude Code 固定・光り方固定 | **Antigravity / Claude Code ワンクリック導入 ＋ 汎用ローカル HTTP API（`127.0.0.1:17385`）**・状態 × 4 灯を自由カスタム |
| **オンボードメモリ** | 最終同期プリセットの裏保持のみ | **6 スロットの読み出し・個別編集・レイヤー一括書き込み**＋パッシブ運用対応 |
| **レイヤー切替** | アプリ自動切替 / GUI 切替 | **QMK/VIA 風の物理キーレイヤー切替（指定・循環・Momentary 押下中一時切替）**＋アプリ別自動切替 |
| **常駐体験・プライバシー** | ウィンドウ常駐・バッテリーは画面を開いて確認 | **Rust 製超軽量メニューバー常駐（格納時 Dock 自動非表示・バッテリー常時表示）**・アカウント不要・完全ローカル動作 |

---

## 主な機能

- **完全ローカル動作**: HID 制御・キー設定・AI フック連携はすべてローカル完結（バージョン確認のみ 1 日 1 回 GitHub Releases を参照・設定で OFF 可能）。
- **キーマップ & マルチジェスチャー**:
  - 3 つの物理キー＋ノブ（押し込み・右回転・左回転）をビジュアルエディタで自由に割り当て
  - **単押し / ダブルタップ / 長押し / Hold-to-Talk**（`Fn / 🌐` 押しっぱなしでの macOS 音声入力等に対応）
  - ダブルタップ・長押し判定時間（ms）のチューニング
  - ショートカット（キー記録・複数修飾キー対応）、メディアキー（音量・再生・輝度）、スクロール、レイヤー切替（指定・循環・押下中一時切替）、定型テキスト入力、シェルコマンド実行
- **複数レイヤー & アプリ別自動プロファイル**:
  - 最前面の macOS アプリ（Bundle ID）を自動検知してレイヤーを切り替え
  - Antigravity / Codex / Claude Code 等向けプリセットを内蔵
- **AI エージェント連携 & ローカル LED 通知（`127.0.0.1:17385`）**:
  - 外部通信ゼロのローカル HTTP サーバーで、AI の承認待ち・入力待ち・処理中・完了・エラーを AU05 の 4 灯 LED（消灯 / 常灯 / 呼吸）へリアルタイム反映
  - **Antigravity Hooks (`~/.gemini/config/hooks.json`) & Claude Code Hooks (`~/.claude/settings.json`) ワンクリック自動セットアップ / 解除**（既存設定を保持）
  - 状態ごと × 4 灯ごとの LED パターン自由カスタマイズ、完了通知の自動復帰タイマー、AU05 キー押下時の自動クリア
  - Codex CLI や任意のビルドスクリプト・シェルコマンドからも `curl` 1 行で LED 制御可能
- **本体ハードウェア設定 & オンボードメモリ書き換え**:
  - LED モード（全消灯・全灯・ワークモード）・明るさ・4 灯個別パターン・呼吸エフェクト
  - スタンバイ時間・自動スリープ（電源オフ）時間
  - 内蔵マイク有効化・デュアルマイク ノイズリダクション閾値・マイク稼働 LED 点滅
  - **オンボードキーメモリ（6 スロット）書き換え**: アプリ終了中やホスト制御 OFF 時のハードウェア直接出力キーも書き換え可能
- **メニューバー常駐 & 自動アップデート確認**:
  - バッテリー残量（`100%` / `⚡100%`）と接続状態をメニューバーにリアルタイム表示
  - ウィンドウを閉じると Dock アイコンを非表示にしてバックグラウンドで動作し、アプリ終了時はソフトウェアオフライン（`01 01 10 00 00`）を送信して安全に本体へ制御を返還
  - 1 日 1 回 GitHub Releases を自動チェックし、新バージョン公開時にバナー＆メニューバーで通知（設定で自動チェック OFF 可）

---

## インストール方法（macOS）

### Homebrew Cask（推奨）

```bash
brew tap blue1st/taps
brew install --cask vibe-key-configurer
```

### 直接ダウンロード

[GitHub Releases](https://github.com/blue1st/VibeKey-Configurer/releases) から最新の macOS 用インストーラー（`.dmg`）をダウンロードし、`Applications` フォルダにドラッグ＆ドロップしてください。

> **初回起動時の注意（macOS）**: 本アプリは未署名（Notarization なし）のため、Gatekeeper により起動がブロックされた場合はターミナルで以下を実行してください。
> ```bash
> xattr -cr "/Applications/VibeKey Configurer.app"
> ```

---

## 初回セットアップ（macOS 権限）

1. **アクセシビリティ**（システム設定 → プライバシーとセキュリティ → アクセシビリティ）:
   カスタムショートカット・`Fn` Hold-to-Talk・スクロール・メディアキーの送信に必要です。アプリ内の「モニター & システム」タブから設定画面を直接開けます。
2. **入力監視**（必要な場合）:
   AU05 HID デバイスを開けないエラーが出た場合に許可してください。

---

## ローカル LED 通知 API の使い方

デフォルトで `http://127.0.0.1:17385` で待ち受けます（外部ネットワークからはアクセス不可）。

```bash
# 承認待ち（K2 呼吸 + K3 常灯）
curl -s http://127.0.0.1:17385/state/waiting

# ビルド成功で完了呼吸 / 失敗で注意呼吸
npm run build && curl -s http://127.0.0.1:17385/state/done || curl -s http://127.0.0.1:17385/state/attention

# 4 灯を直接指定（0=消灯, 1=常灯, 2=呼吸）+ 30 秒後に自動復帰
curl -s -X POST http://127.0.0.1:17385/state \
  -H 'Content-Type: application/json' \
  -d '{"leds":[0,2,0,1],"message":"レビュー待ち","ttl_sec":30}'
```

---

## 開発・ビルド方法

```bash
# 依存関係インストール
npm ci

# 開発モード
npm run tauri dev

# macOS アプリ（.app）ビルド
npm run build:app

# 実機 HID プローブのみ実行（読み取り専用）
cd src-tauri && cargo run --example probe
```

## License

[MIT](LICENSE)
