# Trains the network that ranks candidates before contact rewiring, and writes the weights that the engine carries.
#
#   rrtisan lessons learn.bin --maps 21000 --first 1000000
#   rrtisan lessons test.bin --maps 2100 --first 9000000
#   python research/ranking/rank.py learn.bin test.bin crates/engine/src/rewire/rank.bin
#
# The program itself needs neither Python nor this file. The network here and the one in crates/engine/src/rewire/net.rs are
# the same; `--check` compares the two on the lessons.
import argparse
import json
import math
import time

import numpy as np
import torch
import torch.nn.functional as F
from torch import nn

ap = argparse.ArgumentParser()
ap.add_argument("learn")
ap.add_argument("test")
ap.add_argument("out")
ap.add_argument("--steps", type=int, default=12000)
ap.add_argument("--width", type=int, default=32)
ap.add_argument("--heads", type=int, default=4)
ap.add_argument("--own", type=int, default=2)
ap.add_argument("--among", type=int, default=1)
ap.add_argument("--gamma", type=float, default=2.0, help="weight of the regression beside the ranking")
ap.add_argument("--lost", type=float, default=20.0, help="weight of the expected loss of the choice")
ap.add_argument("--rate", type=float, default=1e-3)
ap.add_argument("--kappa", type=float, default=0.02, help="temperature of the ranking")
ap.add_argument("--batch", type=int, default=256)
ap.add_argument("--seed", type=int, default=1)
ap.add_argument("--check", action="store_true", help="only compare the engine's answers in the test file with these")
a = ap.parse_args()
torch.manual_seed(a.seed)
dev = "cuda" if torch.cuda.is_available() else "cpu"
MOST, SET = 16, 32


def read(path):
    """Rounds as padded arrays: tokens, heads, excess, share left, and the engine's own answers."""
    with open(path, "rb") as f:
        size = json.loads(f.readline())
        v = np.frombuffer(f.read(), dtype="<f4")
    T, H = size["token"], size["head"]
    rounds, i = [], 0
    while i < len(v):
        m, kind = int(v[i]), int(v[i + 1])
        i += 2
        r = []
        for _ in range(m):
            k = int(v[i])
            r.append((k, v[i + 1], v[i + 2], v[i + 3], v[i + 4 : i + 4 + H], v[i + 4 + H : i + 4 + H + k * T].reshape(k, T)))
            i += 4 + H + k * T
        rounds.append((kind, r[:SET]))
    n = len(rounds)
    out = {
        "tok": np.zeros((n, SET, MOST, T), "f4"), "len": np.zeros((n, SET), "i8"), "head": np.zeros((n, SET, H), "f4"),
        "ex": np.zeros((n, SET), "f4"), "left": np.ones((n, SET), "f4"), "rust": np.zeros((n, SET), "f4"),
        "on": np.zeros((n, SET), "?"), "kind": np.array([r[0] for r in rounds]),
    }
    for j, (_, r) in enumerate(rounds):
        for c, (k, ex, left, g, h, t) in enumerate(r):
            q = min(k, MOST)
            out["tok"][j, c, :q], out["len"][j, c], out["head"][j, c] = t[:q], q, h
            out["ex"][j, c], out["left"][j, c], out["rust"][j, c], out["on"][j, c] = ex, left, g, True
    return {k: torch.from_numpy(x) for k, x in out.items()}


class Block(nn.Module):
    def __init__(s, d, h, fade):
        super().__init__()
        s.h, s.fade = h, fade
        s.n1, s.n2 = nn.LayerNorm(d), nn.LayerNorm(d)
        s.qkv, s.out, s.up, s.down = nn.Linear(d, 3 * d), nn.Linear(d, d), nn.Linear(d, 2 * d), nn.Linear(2 * d, d)
        if fade:
            # Starts at log(1/rho) for rho = 0.81, the decay of a change along a path in a typical map.
            s.beta = nn.Parameter(torch.full((h,), math.log(math.expm1(math.log(1 / 0.81)))))

    def forward(s, x, on):
        B, n, d = x.shape
        q, k, v = s.qkv(s.n1(x)).view(B, n, 3, s.h, d // s.h).permute(2, 0, 3, 1, 4)
        w = q @ k.transpose(-1, -2) / math.sqrt(d // s.h)
        if s.fade:
            i = torch.arange(n, device=x.device)
            w = w - F.softplus(s.beta)[None, :, None, None] * (i[None] - i[:, None]).abs()
        w = w.masked_fill(~on[:, None, None, :], -1e9).softmax(-1)
        x = x + s.out((w @ v).transpose(1, 2).reshape(B, n, d))
        return x + s.down(F.relu(s.up(s.n2(x))))


class Rank(nn.Module):
    def __init__(s, T, H, d, h, own, among):
        super().__init__()
        s.token, s.head = nn.Linear(T, d), nn.Linear(H, d)
        s.own = nn.ModuleList(Block(d, h, True) for _ in range(own))
        s.among = nn.ModuleList(Block(d, h, False) for _ in range(among))
        s.ask = nn.Parameter(torch.randn(d) * 0.1)
        s.last, s.answer = nn.LayerNorm(d), nn.Linear(d, 1)
        # At the beginning every path is expected to keep the same share, and the ranking is the one by cost.
        nn.init.zeros_(s.answer.weight)
        nn.init.constant_(s.answer.bias, 3.0)

    def forward(s, tok, length, head, on):
        B, M, K, T = tok.shape
        here = torch.arange(K, device=tok.device)[None] < length.view(-1, 1)
        # A path without corners has nothing to attend to; it keeps one empty place, whose value is dropped below.
        safe = here.clone()
        safe[:, 0] = True
        x = s.token(tok.view(B * M, K, T))
        for b in s.own:
            x = b(x, safe)
        w = (x @ s.ask).masked_fill(~safe, -1e9).softmax(-1)
        x = (w[..., None] * x).sum(1) * here.any(1, keepdim=True)
        y = s.head(head) + x.view(B, M, -1)
        for b in s.among:
            y = b(y, on)
        return s.answer(s.last(y)).squeeze(-1).masked_fill(~on, 0.0)


def judge(d, pick):
    """What a choice leaves over the best one of its round, as a share of the excess cost, and how often it is the best."""
    end = torch.where(d["on"] & torch.isfinite(d["left"]), d["left"] * d["ex"], torch.inf)
    best = end.min(1).values
    got = end.gather(1, pick[:, None]).squeeze(1)
    ok = torch.isfinite(best)
    gap = ((got - best) / best.clamp_min(1e-6))[ok].clamp_max(10)
    return (gap < 1e-3).float().mean().item(), gap.mean().item(), gap.median().item(), ok


test = {k: v.to(dev) for k, v in read(a.test).items()}
T, H = test["tok"].shape[-1], test["head"].shape[-1]
model = Rank(T, H, a.width, a.heads, a.own, a.among).to(dev)


def answers(d, size=2048, model=None):
    model = model or globals().get("mean") or globals()["model"]
    out = []
    with torch.no_grad():
        for i in range(0, len(d["on"]), size):
            out.append(torch.sigmoid(model(d["tok"][i : i + size], d["len"][i : i + size], d["head"][i : i + size], d["on"][i : i + size])))
    return torch.cat(out)


def load(path):
    with open(path, "rb") as f:
        head = json.loads(f.readline())
        v = np.frombuffer(f.read(), "<f4").copy()
    s, i = {}, 0
    for name, shape in head["tensors"]:
        n = int(np.prod(shape))
        s[name] = torch.from_numpy(v[i : i + n].reshape(shape))
        i += n
    model.load_state_dict(s)


def report(name, pick):
    hit, mean, med, _ = judge(test, pick)
    print(f"{name:10} best of its round {hit:6.1%}   mean loss {mean:7.2%}   median loss {med:7.2%}", flush=True)


cost = torch.where(test["on"], test["ex"], torch.inf)
if a.check:
    load(a.out)
    g = answers(test)
    far = (g - test["rust"]).abs()[test["on"] & (test["len"] < MOST)].max().item()
    print(f"greatest difference between the two programs: {far:.2e}")
    report("network", torch.where(test["on"], g * test["ex"], torch.inf).argmin(1))
    raise SystemExit(far > 1e-3)

learn = {k: v.to(dev) for k, v in read(a.learn).items()}
print(f"{len(learn['on'])} rounds to learn from, {len(test['on'])} to test, {sum(p.numel() for p in model.parameters())} weights", flush=True)
report("cost", cost.argmin(1))
report("random", (torch.rand_like(cost) * test["on"]).argmax(1))
opt = torch.optim.AdamW(model.parameters(), lr=a.rate, weight_decay=1e-3)
plan = torch.optim.lr_scheduler.OneCycleLR(opt, a.rate, total_steps=a.steps, pct_start=0.1)
mean = torch.optim.swa_utils.AveragedModel(model, multi_avg_fn=torch.optim.swa_utils.get_ema_multi_avg_fn(0.998))
began = time.time()
for step in range(1, a.steps + 1):
    i = torch.randint(len(learn["on"]), (a.batch,), device=dev)
    d = {k: v[i] for k, v in learn.items()}
    # A path that could not be kept counts as one that rewiring did not help, and the worse for it.
    ok = torch.isfinite(d["left"])
    left = torch.where(ok, d["left"], torch.ones_like(d["left"])).clamp(0, 1)
    end = torch.where(ok, left * d["ex"], 2 * d["ex"])
    g = torch.sigmoid(model(d["tok"], d["len"], d["head"], d["on"]))
    # Differences count in proportion to what the best one of the round leaves.
    least = torch.where(d["on"], end, torch.inf).min(1, keepdim=True).values.clamp_min(1e-6)
    off = ~d["on"]
    want = (-(end / least - 1).clamp_max(1e3) / a.kappa).masked_fill(off, -1e9).softmax(1)
    have = (-torch.log((g * d["ex"]).clamp_min(1e-9) / least) / a.kappa).masked_fill(off, -1e9).log_softmax(1)
    # What the choice would lose on the average, beside the likelihood of the right one.
    lost = (have.exp() * (end / least - 1).clamp(0, 1).masked_fill(off, 0.0)).sum(1).mean()
    loss = -(want * have.clamp_min(-50)).sum(1).mean() + a.lost * lost + a.gamma * ((g - left) ** 2)[d["on"]].mean()
    opt.zero_grad()
    loss.backward()
    nn.utils.clip_grad_norm_(model.parameters(), 1.0)
    opt.step()
    plan.step()
    mean.update_parameters(model)
    if step % (a.steps // 8) == 0:
        print(f"{step:6} {time.time() - began:5.0f} s  loss {loss.item():.3f}", end="   ")
        report("network", torch.where(test["on"], answers(test) * test["ex"], torch.inf).argmin(1))

names = ["clutter", "traffic", "city", "city", "city busy", "forest", "maze"]
net = torch.where(test["on"], answers(test) * test["ex"], torch.inf).argmin(1)
for k in (0, 1, 2, 4, 5, 6):
    at = (test["kind"] == k) | (test["kind"] == 3) * (k == 2)
    part = {n: v[at] for n, v in test.items()}
    (h0, m0, *_), (h1, m1, *_) = judge(part, cost[at].argmin(1)), judge(part, net[at])
    print(f"{names[k]:10} cost {h0:6.1%} {m0:7.2%}   network {h1:6.1%} {m1:7.2%}")
s = mean.module.state_dict()
with open(a.out, "wb") as f:
    head = {"d": a.width, "heads": a.heads, "own": a.own, "among": a.among, "tensors": [[k, list(v.shape)] for k, v in s.items()]}
    f.write((json.dumps(head) + "\n").encode())
    for v in s.values():
        f.write(v.cpu().numpy().astype("<f4").tobytes())
