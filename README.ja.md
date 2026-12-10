# QuotaTray

[![License: MIT](https://img.shields.io/badge/License-MIT-3b82f6.svg)](LICENSE)
[![Platform: Windows & macOS](https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20macOS-0078d4.svg)](#インストールとダウンロード)
[![Release: v1.1.0](https://img.shields.io/badge/Release-v1.1.0-10b981.svg)](CHANGELOG.md)
[![Built with Tauri 2 & Rust](https://img.shields.io/badge/Tauri%202-Rust%20%2B%20React%2019-f97316.svg)](src-tauri/Cargo.toml)
[![バグ報告](https://img.shields.io/badge/Bug%20Feedback-342175320%40qq.com-ec4899.svg)](mailto:342175320@qq.com)

<p align="center">
  <a href="README.md"><strong>English</strong></a> · <a href="README.zh-CN.md"><strong>简体中文</strong></a> · <strong>日本語</strong>
</p>

**高速・軽量（約 `5 MB`）・なめらか・24時間365日安定稼働する Windows & macOS 向けすりガラス調（Frosted Glass）ローカル AI クォータ＆Coding Plan モニター（MIT ライセンス）。**

`388 × 540` の透明感あるすりガラス調トレイポップオーバー（`Alt+Q`）と、余白ゼロの**ホワイトリスト式 縦横切り替えデスクトップ・ドックバー**から、**20 種類以上の AI コーディング IDE、常駐 Web エージェント、Coding Plan、API 残高**を一元監視できます：**Antigravity**、**ChatGPT & OpenAI Dots**、**xAI Grok / Grok Bot**、**Meta Muse**、**Claude Code**、**OpenAI Codex**、**Cursor**、**GitHub Copilot**、**Gemini CLI**、**Trae**、**Qoder**、**WorkBuddy**、**ZCode**、**Volcengine Ark（火山方舟）**、**Alibaba Bailian（阿里雲百煉）**、**Zhipu GLM / MiniMax / Kimi Coding Plan**、**DeepSeek / SiliconFlow / OpenRouter / Moonshot** などに対応。

![QuotaTray v1.1 スクリーンショット](docs/screenshot.png)

## ✨ v1.1 の主な特徴

1. **ホワイトリスト選択モード（`+ Apps`）＆余白ゼロのドックバー**
   - 初回起動時はシンプルに **Antigravity** のみを表示。未設定のアカウントやローカルポートで画面が散らかることはありません。タイトルバーの **`+ Apps`** でチェックを入れたアプリだけがパネルとデスクトップバーに 1:1 で表示され、チェックを外すと **0 ピクセルの空白も残さず**完全に消えます。
2. **新規ウィンドウを開かないバックグラウンド無窓ブラウザ同期**
   - 普段使っているブラウザ（Turbo ブラウザ等）の既存ログインセッションを読み取り専用スナップショットで再利用し、新しいブラウザ画面を開くことなくバックグラウンドで **ChatGPT & Dots**、**Grok / Grok Bot**、**Meta Muse**、**Volcengine Ark Coding Plan** の最新クォータを静かに同期します。
3. **「周期リセット型プログレスバー」と「クレジット残数表示」の明確な分離**
   - `5 時間` / `週間` / `月間` で自動リセットされるサブスクリプション枠のみ、パーセント進捗バー・Pace Tick（時間経過目安線）・リセットまでのカウントダウンを表示。
   - **クレジット／ポイント／従量残高型プラットフォーム**（Qoder、Trae、WorkBuddy、OpenRouter、追加クレジットパック等）は不要なパーセントバーを表示せず、**残りポイント・残高の数値のみ**（例：`1610 pts`、`$37.50`）をすっきり表示します。
4. **マルチプールのスマート優先表示＆通知スパム防止**
   - Antigravity の独立モデルプール（例：`Claude & GPT` と `Gemini`）において片方が 0% になっても、デスクトップバーは自動的に**まだ利用可能なプールの残り枠**を表示し続けます。また通知履歴を `alerts-state.json` に永続化し、枠を使い切った際の繰り返し通知を防止します（1 リセット周期につき最大 1 回のみ通知）。
5. **5 種類のすりガラス＆ミニマルスキン＋コーディング邪魔よけゴースト透過**
   - `Obsidian Glass`、`Frost Glass`、`Antigravity Dark`、`Claude Light`、`Claude Dark` の 5 テーマを搭載。ドックバーは**横置き ⇔ 縦置き**のワンクリック切り替えと全画面ドラッグ移動に対応し、マウスを重ねると自動的に透明度 `24%` にフェードしてエディタ上のコードを隠しません。

## 対応サービス一覧（20+ チャネル）

| カテゴリ | サービス名 | 取得メカニズム |
|---|---|---|
| **AI IDE** | **Antigravity (2.0 / IDE / CLI)** | `<1ms` ローカルスナップショット直読（`Gemini` / `Claude & GPT` 5h・週枠、トークン＆USD 換算） |
| | **Trae / Trae CN / SOLO** | ローカル状態自動検出＋`Cloud-IDE-JWT` による残り Fast リクエスト／クレジット監視 |
| | **Qoder / Qoder CN** | ローカル状態検出＋PAT / セッショントークンによる残り `Big Model Credits` 表示 |
| | **Zhipu ZCode** | `~/.zcode/v2` の Coding Plan キャッシュ＆認証情報を自動読み取り |
| | **WorkBuddy / CodeBuddy** | `~/.workbuddy-ai` / `~/.codebuddy` 読み取り＋月間残りクレジット表示 |
| | **Cursor** | ローカルセッションまたはトークン → `GetCurrentPeriodUsage` 月間クォータ |
| | **GitHub Copilot** | ローカル Copilot 認証または `gh auth token` → 月間 Premium リクエスト枠 |
| **Web & 常駐エージェント** | **ChatGPT & OpenAI Dots** | 既存ブラウザセッションからの無窓同期（`/backend-api/wham/usage` 5h・週間共有プール） |
| | **xAI Grok / Grok Bot** | 既存ブラウザセッションからの無窓同期（`/rest/rate-limits` および週間共有プール） |
| | **Meta Muse (`muse.ai`)** | 毎週リセットされるトークン枠（`100M` / `500M` / `3B`）と追加クレジットを同期 |
| **コーディング CLI** | **Claude Code** | `statusLine` パイプ、OAuth `/api/oauth/usage`、`ANTHROPIC_BASE_URL` 自動ルーティング |
| | **OpenAI Codex** | ChatGPT OAuth（自動トークン更新）、64 KB セッションログ末尾高速読み取り |
| | **Gemini CLI** | `~/.gemini/oauth_creds.json` → Code Assist `retrieveUserQuota` |
| **Coding Plan** | **Volcengine Ark (火山方舟 Coding Plan)** | 無窓ブラウザ同期（5h / 週 / 月）または純 Rust `HMAC-SHA256` 署名 `ListSeatInfoUsages` OpenAPI (`AK:SK`) |
| | **Alibaba Bailian (阿里雲百煉 Token/Coding Plan)** | コンソール購読ページ同期または公式 `bl usage coding-plan --output json` CLI |
| | **Zhipu GLM / MiniMax / Kimi Code** | 各公式 Coding Plan クォータ API（5h・週間トークン／プロンプト枠） |
| **API 残高** | **New-API / DeepSeek / SiliconFlow / OpenRouter / Moonshot** | 公式リアルタイム残高 API＋`cc-switch` 重複排除自動検出 |

## インストールとダウンロード

[**GitHub Releases**](../../releases/latest) から最新版をダウンロードしてください：

| パッケージ | 対応 OS / アーキテクチャ | 用途 |
|---|---|---|
| `QuotaTray_1.1.0_x64-setup.exe` | Windows 10/11 x64 (~5.2 MB) | 標準インストーラー版（NSIS・推奨） |
| `QuotaTray_1.1.0_x64_portable.zip` | Windows 10/11 x64 (~4.3 MB) | インストール不要のポータブル単一 `.exe` 版 |
| `QuotaTray_1.1.0_x64_en-US.msi` | Windows 10/11 x64 (~6.6 MB) | 法人・エンタープライズ展開向け MSI 版 |
| `QuotaTray_1.1.0_aarch64.dmg` | macOS Apple Silicon (M1–M4) | macOS メニューバー＆ドックバー版（Apple Silicon） |
| `QuotaTray_1.1.0_x64.dmg` | macOS Intel (`x86_64`) | macOS メニューバー版（Intel Mac） |

> 起動後はいつでも **`Alt+Q`** ショートカットですりガラス調パネルを呼び出し・収納できます。

## デスクトップ＆CLI デュアルモード

```powershell
quotatray                 # すりガラス調トレイモニター＆デスクトップバーを起動
quotatray status          # ターミナルに現在のクォータ一覧を表示（無窓ブラウザ同期対応）
quotatray status --fast   # ネットワーク通信ゼロ (<15ms, 100倍以上高速) でローカル＆キャッシュを即座に出力
quotatray status --json   # スクリプトやステータスバー連携用の JSON を出力
```

## プライバシーとクリーンルーム MIT 設計

- **100% ローカル通信**：QuotaTray 独自のクラウドサーバーやテレメトリ送信は一切なく、チャット履歴の読み取りも行いません。
- **厳格な読み取り専用**：外部 IDE / CLI のデータベースやブラウザセッションは読み取り専用でアクセスし、設定を書き換えません。
- **OS バインド暗号化（Windows DPAPI）**：入力された API キーやトークンは **Windows DPAPI (`CryptProtectData`)** によりログイン中のユーザーアカウントに紐づけて暗号化保存されます（macOS / Unix では `0600` パーミッションを強制）。
- **SHA-256 検証付きワンクリック更新**：アプリ内アップデーターは実行前に `SHA256SUMS.txt` の SHA-256 ハッシュを厳密に検証します。

## バグ報告・お問い合わせ

不具合の報告、クォータ解析のズレ、新しい AI サービスへの対応リクエストがありましたら、お気軽にご連絡ください：
- **メール（バグ報告・要望）**：[**342175320@qq.com**](mailto:342175320@qq.com)
- **GitHub Issues**：[Issue を作成する](../../issues/new/choose)

## ライセンス

MIT
