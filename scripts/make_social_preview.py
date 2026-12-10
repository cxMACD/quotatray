"""Renders GitHub's official 1280x640 OpenGraph Social Preview banner (`docs/social-preview.png`)
using headless Microsoft Edge against `dist/`."""
import functools
import http.server
import os
import subprocess
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIST = os.path.join(ROOT, "dist")
OUT = os.path.join(ROOT, "docs", "social-preview.png")

SOCIAL_HTML = """<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    width: 1280px;
    height: 640px;
    position: relative;
    background: linear-gradient(135deg, #0b101d 0%, #17233b 45%, #2b3a5c 78%, #4d4468 100%);
    font-family: "Segoe UI Variable Display", "Segoe UI Variable Text", "Microsoft YaHei UI", system-ui, sans-serif;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 44px 62px;
    overflow: hidden;
    color: #f8fafc;
  }
  .bg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    z-index: 0;
  }
  .copy {
    position: relative;
    z-index: 2;
    max-width: 540px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .pill-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .pill {
    padding: 5px 12px;
    border-radius: 999px;
    font-size: 13px;
    font-weight: 650;
    background: rgba(76, 139, 245, 0.22);
    border: 1px solid rgba(96, 165, 250, 0.45);
    color: #93c5fd;
  }
  .pill.mit {
    background: rgba(16, 185, 129, 0.18);
    border-color: rgba(52, 211, 153, 0.45);
    color: #6ee7b7;
  }
  h1 {
    font-size: 56px;
    font-weight: 800;
    letter-spacing: -0.03em;
    line-height: 1.05;
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .sub {
    font-size: 22px;
    font-weight: 600;
    line-height: 1.42;
    color: rgba(241, 245, 249, 0.92);
  }
  .points {
    display: flex;
    flex-direction: column;
    gap: 9px;
    margin-top: 4px;
    font-size: 15px;
    color: rgba(226, 232, 240, 0.82);
  }
  .points div::before {
    content: "✦ ";
    color: #60a5fa;
  }
  .dock-box {
    margin-top: 8px;
    width: 454px;
    height: 62px;
    border-radius: 14px;
    overflow: hidden;
    box-shadow: 0 18px 42px rgba(0, 0, 0, 0.42);
  }
  .dock-box iframe {
    width: 454px;
    height: 62px;
    border: none;
    background: transparent;
  }
  .visuals {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 18px;
  }
  .v-strip {
    width: 68px;
    height: 468px;
    border-radius: 14px;
    overflow: hidden;
    box-shadow: 0 22px 50px rgba(0, 0, 0, 0.45);
  }
  .v-strip iframe {
    width: 68px;
    height: 468px;
    border: none;
    background: transparent;
  }
  .popover {
    width: 388px;
    height: 540px;
    border-radius: 14px;
    overflow: hidden;
    box-shadow: 0 28px 68px rgba(0, 0, 0, 0.54);
  }
  .popover iframe {
    width: 388px;
    height: 540px;
    border: none;
    background: transparent;
  }
</style>
</head>
<body>
  <svg class="bg" viewBox="0 0 1280 640" preserveAspectRatio="none">
    <defs>
      <radialGradient id="g1" cx="76%" cy="24%" r="48%">
        <stop offset="0%" stop-color="#f59e0b" stop-opacity="0.34" />
        <stop offset="100%" stop-color="#f59e0b" stop-opacity="0" />
      </radialGradient>
      <radialGradient id="g2" cx="22%" cy="22%" r="48%">
        <stop offset="0%" stop-color="#3b82f6" stop-opacity="0.36" />
        <stop offset="100%" stop-color="#3b82f6" stop-opacity="0" />
      </radialGradient>
    </defs>
    <rect width="1280" height="640" fill="url(#g1)" />
    <rect width="1280" height="640" fill="url(#g2)" />
    <path d="M0 470 L260 350 L530 445 L820 295 L1080 410 L1280 330 L1280 640 L0 640 Z" fill="#0f172a" fill-opacity="0.72" />
  </svg>

  <div class="copy">
    <div class="pill-row">
      <span class="pill mit">MIT Open Source</span>
      <span class="pill">Windows 10 / 11 · Tauri 2 + Rust</span>
    </div>
    <h1>
      <svg width="46" height="46" viewBox="0 0 20 20">
        <circle cx="10" cy="10" r="7.4" stroke="#60a5fa" stroke-opacity="0.28" stroke-width="2.4" fill="none" />
        <path d="M10 2.6 A7.4 7.4 0 1 1 3.6 13.7" stroke="#60a5fa" stroke-width="2.4" stroke-linecap="round" fill="none" />
      </svg>
      QuotaTray
    </h1>
    <div class="sub">
      真透明毛玻璃 · 横竖多图标防挡胶囊条<br/>
      16+ 国内外 AI 编程套餐与额度一站式本地监控
    </div>
    <div class="points">
      <div>Antigravity · Trae · Qoder · ZCode · WorkBuddy · Cursor · Copilot</div>
      <div>Claude Code · Codex · Gemini CLI · 智谱 GLM · MiniMax · Kimi · 中转站</div>
      <div>电量剩余 % / 已用 % 一键切换 · Pace Tick 时间刻度 · 7×24h 零卡死</div>
    </div>
    <div class="dock-box">
      <iframe allowtransparency="true" src="/index.html?demo=1&view=capsule&theme=frost-glass&orient=horizontal"></iframe>
    </div>
  </div>

  <div class="visuals">
    <div class="v-strip">
      <iframe allowtransparency="true" src="/index.html?demo=1&view=capsule&theme=obsidian-glass&orient=vertical"></iframe>
    </div>
    <div class="popover">
      <iframe allowtransparency="true" src="/index.html?demo=1&theme=obsidian-glass&mode=remaining"></iframe>
    </div>
  </div>
</body>
</html>
"""

def main():
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    tmp_html = os.path.join(DIST, "__social.html")
    with open(tmp_html, "w", encoding="utf-8") as f:
        f.write(SOCIAL_HTML)

    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=DIST)
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    port = httpd.server_address[1]
    threading.Thread(target=httpd.serve_forever, daemon=True).start()

    edge = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
    if not os.path.exists(edge):
        edge = r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"

    profile_dir = os.path.join(os.environ.get("TEMP", "."), f"qt-edge-social-{os.getpid()}")
    try:
        subprocess.run(
            [
                edge,
                "--headless",
                "--disable-gpu",
                "--hide-scrollbars",
                f"--user-data-dir={profile_dir}",
                "--force-device-scale-factor=1",
                "--window-size=1280,640",
                "--virtual-time-budget=2500",
                f"--screenshot={OUT}",
                f"http://127.0.0.1:{port}/__social.html",
            ],
            check=True,
            timeout=30,
        )
        time.sleep(0.2)
        print("Social preview saved:", OUT, "bytes:", os.path.getsize(OUT))
    finally:
        httpd.shutdown()
        if os.path.exists(tmp_html):
            os.remove(tmp_html)

if __name__ == "__main__":
    main()
