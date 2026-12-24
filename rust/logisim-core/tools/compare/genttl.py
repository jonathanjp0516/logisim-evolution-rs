"""Random circuits of TTL chips: genttl.py OUTDIR FIRST_SEED LAST_SEED"""
import re, sys
from gen import *
SRC = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../src/ttl.rs')
CHIPS = [(int(m[1]), int(m[2])) for m in re.finditer(r'^    chip\((\d+), (\d+)', open(SRC).read(), re.M)]

class Circuit:
    def __init__(s): s.b = ''; s.n = 0
    def place(s, lib, name, attrs):
        x, y = 1000 + s.n % 10 * 600, 1000 + s.n // 10 * 600; s.n += 1
        s.b += comp(lib, name, x, y, attrs); return x, y
    def tun(s, x, y, net, w=1): s.b += comp('Wiring', 'Tunnel', x, y, {'label': net, 'width': str(w)})
    def one(s, lib, name, attrs, ports):
        x, y = s.place(lib, name, attrs)
        for dx, dy, net in ports: s.tun(x + dx, y + dy, net)

def make(seed, tmp):
    r = random.Random(seed); c = Circuit(); seq = seed // len(CHIPS) % 4 != 0
    # Calm circuits have one chip with mostly constant controls, so that it
    # gets further than the next random reset.
    calm = seq and r.random() < .5
    long = calm and CHIPS[seed % len(CHIPS)][0] == 744060  # 14 bits to count through
    nets = []
    if seq:
        c.one('Wiring', 'Clock', {}, [(0, 0, 'clk')])
        x, y = c.place('Memory', 'Counter', {'width': '15', 'max': '0x4010' if long else '0x50', 'appearance': 'classic'})
        c.tun(x - 20, y + 20, 'clk'); c.tun(x, y + 10, 'hlt'); c.one('Wiring', 'Pin', {'type': 'output', 'label': 'halt'}, [(0, 0, 'hlt')])
        for k in range(r.randint(8, 14)):
            c.one('Memory', 'Random', {'width': '1', 'seed': str(r.randint(1, 9999)), 'appearance': 'classic'}, [(10, 40, 'clk'), (40, 20, 'r%d' % k)]); nets.append('r%d' % k)
        # signals that are mostly high or mostly low, for resets and enables
        for k in range(4):
            c.one('Gates', r.choice(['OR Gate', 'AND Gate']), {'size': '30', 'inputs': '3'}, [(0, 0, 'm%d' % k)] + [(-30, d, r.choice(nets[:8])) for d in (-10, 0, 10)]); nets.append('m%d' % k)
    else:
        for k in range(r.randint(5, 8)):
            c.one('Wiring', 'Pin', {'type': 'input', 'label': 'i%d' % k}, [(0, 0, 'r%d' % k)]); nets.append('r%d' % k)
    nets += ['zero', 'one']
    c.one('Wiring', 'Ground', {}, [(0, 0, 'zero')]); c.one('Wiring', 'Power', {}, [(0, 0, 'one')])
    dirty = not calm and r.random() < .4
    if dirty:
        # floating now and then, and conflicting now and then
        c.one('Gates', 'Controlled Buffer', {}, [(0, 0, 'z'), (-20, 0, nets[0]), (-10, 10, nets[1])])
        c.one('Gates', 'Buffer', {'size': '20'}, [(0, 0, 'e'), (-20, 0, nets[2])]); c.one('Gates', 'Buffer', {'size': '20'}, [(0, 0, 'e'), (-20, 0, nets[3])])
        nets += ['z', 'e']
    chips = [CHIPS[seed % len(CHIPS)]] + r.sample(CHIPS, 0 if calm else r.choice([0, 1, 3]))
    placed = {}
    for id, _ in chips:
        a = {'facing': r.choice(F)}
        if r.random() < .3: a['VccGndPorts'] = 'true'
        placed[c.place('TTL', str(id), a)] = (str(id), a)
    open(tmp, 'w').write(project([('main', {}, c.b)]))
    ports_ = ports(tmp)['main']; outs = []; todo = []
    for (x, y), (id, a) in placed.items():
        ps = ports_[(id, x, y)]
        for k, (px, py, d, w0) in enumerate(ps):
            if d == 'i':
                if 'VccGndPorts' in a and k >= len(ps) - 2:
                    todo.append((px, py, r.choice(['zero', 'one'][k - len(ps) + 2:][:1] * 9 + nets)))
                elif r.random() > .01: todo.append((px, py, None))
            else:
                net = 'c%d' % len(outs); outs.append(net); c.tun(px, py, net)
                if d == 'b' and r.random() < .6:
                    c.one('Gates', 'Controlled Buffer', {}, [(0, 0, net), (-20, 0, r.choice(nets)), (-10, 10, r.choice(nets))])
                if r.random() < .1: c.one('Wiring', 'Pull Resistor', {'pull': r.choice('01')}, [(0, 0, net)])
    for x, y, net in todo:
        if not net and long: net = 'clk' if ports_[('744060', *next(iter(placed)))][7][:2] == (x, y) else 'zero'
        if not net and calm: net = r.choice(['clk'] * 3 + ['one'] * 4 + ['zero'] * 2 + nets[:3])
        if not net:
            pool = nets if r.random() < .85 or not seq else outs
            net = 'clk' if seq and r.random() < .08 else r.choice(pool)
        c.tun(x, y, net)
    for k, net in enumerate(outs): c.one('Wiring', 'Pin', {'type': 'output', 'label': 'o%d' % k}, [(0, 0, net)])
    return project([('main', {}, c.b)])

if __name__ == '__main__':
    out, lo, hi = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]); tmp = '%s/tmp%d.x' % (out, lo)
    for i in range(lo, hi): open('%s/t%05d.circ' % (out, i), 'w').write(make(i, tmp))
    os.remove(tmp)
