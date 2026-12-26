# Trains the network that says which way around an obstacle to try first, and writes the weights that the engine carries.
#
#   rrtisan lessons learn.bin --maps 24000 --first 1000000
#   rrtisan lessons test.bin --maps 1500 --first 9000000
#   python research/sides/sides.py learn.bin test.bin crates/engine/src/rewire/sides.bin
#
# A lesson is one choice: some ways around an obstacle, each with the numbers that the engine sees of it, and the one that the best
# path of the map takes. The network is a set transformer: the order of the ways does not matter. `--alone` takes the attention out,
# so that every way is judged by itself, to see what the attention is worth.
import argparse
import json
import math

import numpy as np
import torch
import torch.nn.functional as F
from torch import nn

ap = argparse.ArgumentParser()
ap.add_argument("learn")
ap.add_argument("test")
ap.add_argument("out", nargs="?", help="file for the weights")
ap.add_argument("--steps", type=int, default=12000)
ap.add_argument("--size", type=int, default=2048, help="choices per step")
ap.add_argument("--rate", type=float, default=6e-3)
ap.add_argument("--seed", type=int, default=1)
ap.add_argument("--alone", action="store_true", help="without attention")
a = ap.parse_args()

# The engine has these built in.
D, H = 16, 2
# Choices with more ways are rare and left out.
MOST = 8


def read(path):
    """The choices of a file: numbers of the ways, which ways there are, and the right one."""
    with open(path, "rb") as f:
        look = json.loads(f.readline())["look"]
        v = np.frombuffer(f.read(), "<f4")
    rows, i = [], 0
    while i < len(v):
        m = int(v[i])
        if m <= MOST:
            rows.append((v[i + 2 : i + 2 + m * look].reshape(m, look), int(v[i + 1])))
        i += 2 + m * look
    x, on = np.zeros((len(rows), MOST, look), "f4"), np.zeros((len(rows), MOST), "?")
    for j, (w, _) in enumerate(rows):
        x[j, : len(w)], on[j, : len(w)] = w, True
    return torch.from_numpy(x), torch.from_numpy(on), torch.tensor([r[1] for r in rows])


class Sides(nn.Module):
    def __init__(self, look, attention=True):
        super().__init__()
        self.attention = attention
        self.inp, self.n1, self.qkv, self.out = nn.Linear(look, D), nn.LayerNorm(D), nn.Linear(D, 3 * D), nn.Linear(D, D)
        self.n2, self.up, self.down = nn.LayerNorm(D), nn.Linear(D, 2 * D), nn.Linear(2 * D, D)
        self.last, self.ans = nn.LayerNorm(D), nn.Linear(D, 1)

    def forward(self, x, on):
        x = self.inp(x)
        if self.attention:
            b, n, _ = x.shape
            q, k, v = self.qkv(self.n1(x)).view(b, n, 3, H, D // H).permute(2, 0, 3, 1, 4)
            w = q @ k.transpose(-1, -2) / math.sqrt(D // H)
            w = w.masked_fill(~on[:, None, None, :], -1e9).softmax(-1)
            x = x + self.out((w @ v).transpose(1, 2).reshape(b, n, D))
        x = x + self.down(F.relu(self.up(self.n2(x))))
        return self.ans(self.last(x)).squeeze(-1).masked_fill(~on, -1e9)

    def weights(self):
        """All numbers in the order in which the engine reads them."""
        parts = [self.inp, self.n1, self.qkv, self.out, self.n2, self.up, self.down, self.last, self.ans]
        if not self.attention:
            for p in self.out.parameters():
                nn.init.zeros_(p)
        return b"".join(t.detach().cpu().numpy().astype("<f4").tobytes() for p in parts for t in (p.weight, p.bias))


def judge(name, s, k):
    """How often the first way is the right one, and how often one of the first two."""
    rank = (s > s.gather(1, k[:, None])).sum(1)
    print(f"{name:12} right {100 * (rank == 0).float().mean():.1f} %, among the first two {100 * (rank < 2).float().mean():.1f} %")


torch.manual_seed(a.seed)
where = "cuda" if torch.cuda.is_available() else "cpu"
x, on, k = (t.to(where) for t in read(a.learn))
X, On, K = (t.to(where) for t in read(a.test))
print(f"{len(k)} choices to learn from, {len(K)} from other maps to test")
# The first number of a way is what it adds to the cost.
judge("cheapest", (-X[..., 0]).masked_fill(~On, -1e9), K)
net = Sides(x.shape[-1], not a.alone).to(where)
opt = torch.optim.AdamW(net.parameters(), a.rate, weight_decay=0.01)
plan = torch.optim.lr_scheduler.OneCycleLR(opt, a.rate, a.steps)
for _ in range(a.steps):
    j = torch.randint(len(k), (a.size,), device=where)
    loss = F.cross_entropy(net(x[j], on[j]), k[j])
    opt.zero_grad()
    loss.backward()
    nn.utils.clip_grad_norm_(net.parameters(), 1.0)
    opt.step()
    plan.step()
with torch.no_grad():
    s = net(X, On)
judge("alone" if a.alone else "transformer", s, K)
print(f"loss {F.cross_entropy(s, K):.4f} with {sum(p.numel() for p in net.parameters())} weights")
if a.out:
    with open(a.out, "wb") as f:
        f.write(net.weights())
