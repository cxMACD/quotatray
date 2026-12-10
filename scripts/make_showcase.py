"""Renders a 2x Retina v0.3 showcase hero image featuring:
- Frost Glass Horizontal Multi-Agent Dock Strip
- Obsidian Glass Popover (Remaining % Battery Mode)
- Obsidian Glass Vertical Multi-Agent Side Strip
- Frost Glass Popover (Used % Cumulative Mode)
over a vector alpine twilight wallpaper using headless Microsoft Edge."""
import functools
import http.server
import os
import subprocess
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIST = os.path.join(ROOT, "dist")
OUT = os.path.join(ROOT, "docs", "screenshot.png")

SHOWCASE_HTML = """<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    width: 1020px;
    height: 716px;
    position: relative;
    background: linear-gradient(155deg, #101726 0%, #1d2b45 36%, #3c4b6e 68%, #6d597a 100%);
    font-family: "Segoe UI Variable Text", "Microsoft YaHei UI", system-ui, sans-serif;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    overflow: hidden;
  }
  .bg-wallpaper {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    z-index: 0;
    pointer-events: none;
  }
  .top-dock {
    position: relative;
    z-index: 2;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }
  .h-dock-frame {
    width: 440px;
    height: 62px;
    display: flex;
    align-items: center;
    justify-content: center;
    filter: drop-shadow(0 16px 34px rgba(8, 12, 22, 0.42));
  }
  .h-dock-frame iframe {
    width: 440px;
    height: 62px;
    border: none;
    background: transparent;
    display: block;
  }
  .main-stage {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 26px;
  }
  .col {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }
  .popover-wrap {
    width: 388px;
    height: 536px;
    border-radius: 14px;
    overflow: hidden;
    box-shadow: 0 26px 64px rgba(6, 9, 18, 0.48);
  }
  .popover-wrap iframe {
    width: 388px;
    height: 536px;
    border: none;
    background: transparent;
    display: block;
  }
  .v-dock-wrap {
    width: 68px;
    height: 410px;
    display: flex;
    align-items: center;
    justify-content: center;
    filter: drop-shadow(0 20px 42px rgba(6, 9, 18, 0.46));
  }
  .v-dock-wrap iframe {
    width: 68px;
    height: 410px;
    border: none;
    background: transparent;
    display: block;
  }
  .caption {
    font-size: 12px;
    font-weight: 550;
    letter-spacing: 0.02em;
    color: rgba(245, 247, 252, 0.88);
    text-shadow: 0 1px 4px rgba(0, 0, 0, 0.45);
  }
</style>
</head>
<body>
  <svg class="bg-wallpaper" viewBox="0 0 1020 716" preserveAspectRatio="none">
    <defs>
      <radialGradient id="glowA" cx="24%" cy="22%" r="48%">
        <stop offset="0%" stop-color="#60a5fa" stop-opacity="0.45" />
        <stop offset="100%" stop-color="#60a5fa" stop-opacity="0" />
      </radialGradient>
      <radialGradient id="glowB" cx="78%" cy="28%" r="46%">
        <stop offset="0%" stop-color="#f59e0b" stop-opacity="0.38" />
        <stop offset="100%" stop-color="#f43f5e" stop-opacity="0" />
      </radialGradient>
      <linearGradient id="ridge1" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="#334155" stop-opacity="0.78" />
        <stop offset="100%" stop-color="#0f172a" stop-opacity="0.96" />
      </linearGradient>
      <linearGradient id="ridge2" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="#1e293b" stop-opacity="0.9" />
        <stop offset="100%" stop-color="#090d16" stop-opacity="0.98" />
      </linearGradient>
    </defs>
    <rect width="1020" height="716" fill="url(#glowA)" />
    <rect width="1020" height="716" fill="url(#glowB)" />
    <circle cx="770" cy="175" r="78" fill="#fde68a" fill-opacity="0.22" />
    <path d="M0 440 L170 315 L330 395 L520 265 L710 385 L880 285 L1020 365 L1020 716 L0 716 Z" fill="url(#ridge1)" />
    <path d="M0 530 L230 410 L430 495 L650 375 L845 480 L1020 405 L1020 716 L0 716 Z" fill="url(#ridge2)" />
  </svg>

  <div class="top-dock">
    <div class="h-dock-frame">
      <iframe allowtransparency="true" src="/index.html?demo=1&view=capsule&theme=frost-glass&orient=horizontal&hide=account:1"></iframe>
    </div>
    <div class="caption">Multi-Agent Horizontal Dock · 自选显示应用（取消勾选即紧缩零留空 · 鼠标移入幽灵避让）</div>
  </div>

  <div class="main-stage">
    <div class="col">
      <div class="popover-wrap">
        <iframe allowtransparency="true" src="/index.html?demo=1&theme=obsidian-glass&mode=remaining"></iframe>
      </div>
      <div class="caption">Obsidian Glass · 暗晶毛玻璃（电量剩余 %）</div>
    </div>

    <div class="col">
      <div class="v-dock-wrap">
        <iframe allowtransparency="true" src="/index.html?demo=1&view=capsule&theme=obsidian-glass&orient=vertical&hide=codebuddy,account:1"></iframe>
      </div>
      <div class="caption">纵向自选条</div>
    </div>

    <div class="col">
      <div class="popover-wrap">
        <iframe allowtransparency="true" src="/index.html?demo=1&theme=frost-glass&mode=used&lang=en"></iframe>
      </div>
      <div class="caption">Frost Glass · 白霜毛玻璃（English · Used %）</div>
    </div>
  </div>
</body>
</html>
"""

def main():
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    showcase_path = os.path.join(DIST, "__showcase.html")
    with open(showcase_path, "w", encoding="utf-8") as f:
        f.write(SHOWCASE_HTML)

    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=DIST)
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    port = httpd.server_address[1]
    t = threading.Thread(target=httpd.serve_forever, daemon=True)
    t.start()

    edge = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
    if not os.path.exists(edge):
        edge = r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"

    profile_dir = os.path.join(os.environ.get("TEMP", "."), f"qt-edge-shot-{os.getpid()}")
    try:
        cmd = [
            edge,
            "--headless",
            "--disable-gpu",
            "--hide-scrollbars",
            f"--user-data-dir={profile_dir}",
            "--force-device-scale-factor=2",
            "--window-size=1020,716",
            "--virtual-time-budget=2600",
            f"--screenshot={OUT}",
            f"http://127.0.0.1:{port}/__showcase.html",
        ]
        subprocess.run(cmd, check=True, timeout=30)
        time.sleep(0.3)
        print("Screenshot saved:", OUT, "bytes:", os.path.getsize(OUT))
    finally:
        httpd.shutdown()
        if os.path.exists(showcase_path):
            os.remove(showcase_path)

if __name__ == "__main__":
    main()
