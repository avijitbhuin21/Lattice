"""OpenRouter chat client for the RQ2 agents: tool calls, retries, cost ledger, budget cap."""
from __future__ import annotations

import json
import os
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

APP_TITLE = "1staid4sme-Agent"
# OpenRouter attributes calls to an app by HTTP-Referer; this origin is app 5656195.
APP_URL = "https://1staid4sme.com/"
ROOT = Path(__file__).resolve().parents[2]


def load_env(path: Path = ROOT / ".env") -> None:
    """Load KEY=VALUE lines from .env into os.environ without overriding existing values."""
    if not path.exists():
        return
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        os.environ.setdefault(k.strip(), v.strip().strip('"').strip("'"))


class BudgetExceeded(RuntimeError):
    """Raised when cumulative spend passes the configured cap."""


class Client:
    """Thread-safe OpenRouter client that records every call to a JSONL ledger."""

    def __init__(self, ledger: Path, budget_usd: float, model: str | None = None):
        load_env()
        self.key = os.environ["OPENROUTER_API_KEY"]
        self.base = os.environ.get("OPENROUTER_BASE_URL", "https://openrouter.ai/api/v1")
        self.model = model or os.environ.get("OPENROUTER_LLM_MODEL", "z-ai/glm-5.3-flash")
        self.ledger = ledger
        self.budget = budget_usd
        self.lock = threading.Lock()
        self.spent = 0.0
        if ledger.exists():
            for line in ledger.read_text(encoding="utf-8").splitlines():
                if line.strip():
                    self.spent += json.loads(line).get("cost", 0.0) or 0.0

    def chat(self, messages: list[dict], tools: list[dict] | None, *, tag: dict,
             seed: int | None = None, temperature: float = 0.6,
             max_tokens: int = 8000) -> dict:
        """One chat completion; returns the assistant message and records usage under `tag`."""
        with self.lock:
            if self.spent >= self.budget:
                raise BudgetExceeded(f"spent ${self.spent:.2f} of ${self.budget:.2f}")
        body = {"model": self.model, "messages": messages, "temperature": temperature,
                "max_tokens": max_tokens, "usage": {"include": True}}
        if tools:
            body["tools"] = tools
            body["tool_choice"] = "auto"
        if seed is not None:
            body["seed"] = seed
        data = json.dumps(body).encode()
        headers = {"Authorization": f"Bearer {self.key}", "Content-Type": "application/json",
                   "HTTP-Referer": APP_URL, "X-OpenRouter-Title": APP_TITLE, "X-Title": APP_TITLE}
        last_err = None
        for attempt in range(6):
            req = urllib.request.Request(f"{self.base}/chat/completions", data=data,
                                         headers=headers, method="POST")
            t0 = time.time()
            try:
                with urllib.request.urlopen(req, timeout=300) as resp:
                    out = json.loads(resp.read())
                if "error" in out:
                    raise RuntimeError(str(out["error"])[:500])
                if not out.get("choices"):
                    raise RuntimeError("no choices in response")
                break
            except urllib.error.HTTPError as e:
                last_err = f"HTTP {e.code}: {e.read()[:300]!r}"
                if e.code in (400, 401, 402, 403):
                    raise RuntimeError(last_err)
            except Exception as e:  # network, timeout, malformed body
                last_err = str(e)[:300]
            time.sleep(min(60, 2 ** attempt * 2))
        else:
            raise RuntimeError(f"OpenRouter call failed after retries: {last_err}")
        usage = out.get("usage") or {}
        rec = {"t": round(time.time(), 1), "secs": round(time.time() - t0, 1), **tag,
               "model": out.get("model", self.model),
               "prompt_tokens": usage.get("prompt_tokens", 0),
               "completion_tokens": usage.get("completion_tokens", 0),
               "cached_tokens": (usage.get("prompt_tokens_details") or {}).get("cached_tokens", 0),
               "cost": usage.get("cost", 0.0) or 0.0}
        with self.lock:
            self.spent += rec["cost"]
            with self.ledger.open("a", encoding="utf-8") as f:
                f.write(json.dumps(rec) + "\n")
        return {**out["choices"][0]["message"], "_rec": rec}
