# QuotaTray

[![License: MIT](https://img.shields.io/badge/License-MIT-3b82f6.svg)](LICENSE)
[![Platform: Windows & macOS](https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20macOS-0078d4.svg)](#インストールとダウンロード)
[![Release: v1.5.0](https://img.shields.io/badge/Release-v1.5.0-10b981.svg)](CHANGELOG.md)
[![Built with Tauri 2 & Rust](https://img.shields.io/badge/Tauri%202-Rust%20%2B%20React%2019-f97316.svg)](src-tauri/Cargo.toml)
[![バグ報告](https://img.shields.io/badge/Bug%20Feedback-342175320%40qq.com-ec4899.svg)](mailto:342175320@qq.com)

<p align="center">
  <a href="README.md"><strong>English</strong></a> · <a href="README.zh-CN.md"><strong>简体中文</strong></a> · <strong>日本語</strong>
</p>

**高速・軽量（約 `5 MB`）・なめらか・24時間365日安定稼働する Windows & macOS 向けすりガラス調（Frosted Glass）ローカル AI クォータ＆Coding Plan モニター（MIT ライセンス）。**

`388 × 540` の透明感あるすりガラス調トレイポップオーバー（`Alt+Q`）と、余白ゼロの**ホワイトリスト式 縦横切り替えデスクトップ・ドックバー**から、**20 種類以上の AI コーディング IDE、常駐 Web エージェント、Coding Plan、API 残高**を一元監視できます：**Antigravity**、**ChatGPT & OpenAI Dots**、**xAI Grok / Grok Bot**、**Meta Muse**、**Claude Code**、**OpenAI Codex**、**Cursor**、**GitHub Copilot**、**Gemini CLI**、**Trae**、**Qoder**、**WorkBuddy**、**ZCode**、**Volcengine Ark（火山方舟）**、**Alibaba Bailian（阿里雲百煉）**、**Zhipu GLM / MiniMax / Kimi Coding Plan**、**DeepSeek / SiliconFlow / OpenRouter / Moonshot** などに対応。

![QuotaTray v1.1 スクリーンショット](docs/screenshot.png)

## ✨ v1.5 の主な特徴

1. **Vercel 総合利用量＆AI プラン対応＋ログインブラウザ選択（ego 対応）**
   - `vercel.com/~/usage` のクレジット残高・帯域・AI Gateway・v0 利用量を無窓同期（DPAPI 暗号化 Token 直結にも対応）。「Web で開く ↗」で **ego / Turbo / Chrome / Edge / システム既定** から選択してデフォルトプロファイルで開けます。
2. **最小化カプセルのピン留め固定・2段ツールバー・5つのスマート機能**
   - フローティングバーのピンボタン・右クリックメニュー・各行 `📌`・設定画面の 4 箇所で縮小時の表示プラン／サブプールを自由固定。さらに暴走消費アラート、リセット前アラーム、複数アカウント合計ロールアップ、フォーカスプリセット切替、30 日間 CSV/JSON 出力を搭載。
3. **SHA-256 検証付きフルオート・サイレント熱更新**
   - 起動 45 秒後および 6 時間ごとに自動チェック。`SHA256SUMS.txt` を厳密検証した上で、ポータブル単一 `.exe` 版はその場でインプレース置換（自動起動レジストリや MCP パスを維持）、インストーラー版はサイレント更新を実行します。
2. **公式リアルタイム RPC 直結＆レート制限の即時検知**
   - Antigravity のローカル `LanguageServer` 公式 RPC (`RetrieveUserQuotaSummary`) に `<15ms` で直結。複数ブラウザ（`Turbo` / `ego-browser` / `Chrome` / `Edge`）のマルチプロファイル同期に加え、Alibaba Bailian の `HTTP 429` リアルタイム制限プローブと 2 時間キャッシュ期限切れ保護を搭載。
3. **7 日間消費レビュー台帳・サブスク ROI 診断・PNG シェアカード**
   - 24h / 7d 消費トレンド曲線、レート制限回数集計、サブスクリプション費用対効果ランク判定、同一サービスの複数アカウント並列監視、制限解除（回復）アラーム、Webhook リモート通知、ワンクリック匿名化 PNG シェアカード出力に対応。
4. **Win11 白枠ゼロのすりガラス・画面端マグネット格納・マウス透過 HUD**
   - Win32 DWM 属性制御により透明ウィンドウ外周の白枠を完全排除。画面端ドラッグ時の `8px` スリム格納、マウスクリック透過 HUD ロック、フルスクリーンゲーム／プレゼン中の自動非表示に対応。
5. **23 種類以上の AI サービス標準対応＆ローカル MCP サーバー内蔵**
   - Claude Web (`claude.ai`)、Windsurf、Zhipu GLM、MiniMax、DeepSeek、SiliconFlow、OpenRouter を含む 23+ チャネルと、`quotatray mcp` ローカル MCP サーバーを標準搭載。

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
| `QuotaTray_1.5.0_x64-setup.exe` | Windows 10/11 x64 (~5.2 MB) | 標準インストーラー版（NSIS・推奨） |
| `QuotaTray_1.5.0_x64_portable.zip` | Windows 10/11 x64 (~4.3 MB) | インストール不要のポータブル単一 `.exe` 版 |
| `QuotaTray_1.5.0_x64_en-US.msi` | Windows 10/11 x64 (~6.6 MB) | 法人・エンタープライズ展開向け MSI 版 |
| `QuotaTray_1.5.0_aarch64.dmg` | macOS Apple Silicon (M1–M4) | macOS メニューバー＆ドックバー版（Apple Silicon） |
| `QuotaTray_1.5.0_x64.dmg` | macOS Intel (`x86_64`) | macOS メニューバー版（Intel Mac） |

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
